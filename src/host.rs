//! Runs the compiled Blood library in a process of its own, so that a crash or an endless loop in the port
//! is one failed case and not the end of the check.

use crate::peer::{Peer, START};
use crate::program;
use crate::project::{Kind, Project};
use crate::types::{Signature, Type, Value};
use crate::{Res, failed, usage};
use libloading::Library;
use serde_json::{Map, Value as Json, json};
use std::ffi::{CStr, c_char};
use std::io::{self, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{ChildStdout, Command};
use std::time::{Duration, Instant};

/// `(count, input, input_len, out, out_len) -> bytes needed`
type CallFn = unsafe extern "C" fn(u64, *const u8, usize, *mut u8, usize) -> u64;

/// What the generated bridge returns when the packed input does not decode.
const NOT_DECODED: u64 = u64::MAX;

#[derive(Clone, Copy, PartialEq)]
pub enum Op {
    /// Answer the cases.
    Call = 1,
    /// Time: pack all cases, one call, unpack all results.
    Batch = 2,
    /// Time: one call per case.
    Single = 3,
    /// Time: a call that carries no case, which is the price of crossing into Blood.
    Empty = 4,
}

#[derive(Debug)]
pub enum Fault {
    /// Blood stopped the call. The library then returns 0, which looks like an answer, so the trap flag is read after every call.
    Trap(String),
    /// The process ended or did not answer.
    Died(String),
    /// The process could not be started. This says nothing about the code.
    NotStarted(String),
}

impl std::fmt::Display for Fault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Fault::Trap(m) => write!(f, "trap: {}", m.trim_start_matches("trap: ")),
            Fault::Died(m) => write!(f, "the process {m}"),
            Fault::NotStarted(m) => write!(f, "the process did not start: {m}"),
        }
    }
}

// ---- inside the child process ----

struct Loaded {
    call: CallFn,
    last_trap: unsafe extern "C" fn() -> i32,
    trap_msg: unsafe extern "C" fn() -> *const c_char,
    _lib: Library,
}

impl Loaded {
    fn open(path: &Path) -> Result<Loaded, String> {
        // SAFETY: the library was built by this tool from the generated bridge, whose exports have exactly
        // these signatures; `_lib` lives as long as the pointers taken from it.
        unsafe {
            let lib = Library::new(path).map_err(|e| e.to_string())?;
            let call = *lib.get::<CallFn>(b"ba_call\0").map_err(|e| e.to_string())?;
            let last_trap = *lib.get(b"blood_cdylib_last_trap\0").map_err(|e| e.to_string())?;
            let trap_msg = *lib.get(b"blood_last_trap_msg\0").map_err(|e| e.to_string())?;
            Ok(Loaded { call, last_trap, trap_msg, _lib: lib })
        }
    }

    /// Fills the start of `out`, which grows when it is too small, and returns how many bytes are used.
    fn call(&self, count: u64, input: &[u8], out: &mut Vec<u8>) -> Result<usize, String> {
        loop {
            // SAFETY: both pointers come from live slices of the given lengths that do not overlap.
            let n = unsafe { (self.call)(count, input.as_ptr(), input.len(), out.as_mut_ptr(), out.len()) };
            // SAFETY: no arguments; reads the calling thread's trap record.
            if unsafe { (self.last_trap)() } != 0 {
                // SAFETY: the runtime returns null or a NUL-terminated string of its own.
                let msg = unsafe {
                    let p = (self.trap_msg)();
                    if p.is_null() { String::new() } else { CStr::from_ptr(p).to_string_lossy().into_owned() }
                };
                return Err(msg);
            }
            if n == NOT_DECODED {
                return Err("the bridge could not decode its input".into());
            }
            let n = n as usize;
            if n <= out.len() {
                return Ok(n);
            }
            out.resize(n * 2, 0);
        }
    }
}

/// From here on the port cannot start a program, open a file or reach the network: the kernel ends the process.
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
fn lock_down() -> io::Result<()> {
    use libc::{BPF_ABS, BPF_JEQ, BPF_JMP, BPF_K, BPF_LD, BPF_RET, BPF_W, sock_filter, sock_fprog};
    const AUDIT_ARCH_X86_64: u32 = 0xc000_003e;
    let banned = [
        libc::SYS_execve, libc::SYS_execveat, libc::SYS_open, libc::SYS_openat, libc::SYS_openat2, libc::SYS_creat,
        libc::SYS_socket, libc::SYS_connect, libc::SYS_ptrace, libc::SYS_process_vm_readv, libc::SYS_io_uring_setup,
    ];
    let op = |code: u32, jt: u8, jf: u8, k: u32| sock_filter { code: code as u16, jt, jf, k };
    let n = banned.len() as u8;
    let mut f = vec![
        op(BPF_LD | BPF_W | BPF_ABS, 0, 0, 4), // the architecture
        op(BPF_JMP | BPF_JEQ | BPF_K, 0, n + 2, AUDIT_ARCH_X86_64),
        op(BPF_LD | BPF_W | BPF_ABS, 0, 0, 0), // the system call number
    ];
    for (i, nr) in banned.iter().enumerate() {
        f.push(op(BPF_JMP | BPF_JEQ | BPF_K, n - i as u8, 0, *nr as u32));
    }
    f.push(op(BPF_RET | BPF_K, 0, 0, libc::SECCOMP_RET_ALLOW));
    f.push(op(BPF_RET | BPF_K, 0, 0, libc::SECCOMP_RET_KILL_PROCESS));
    let prog = sock_fprog { len: f.len() as u16, filter: f.as_mut_ptr() };
    // A port that dies is an answer, not something to debug here; writing a core file takes seconds.
    let none = libc::rlimit { rlim_cur: 0, rlim_max: 0 };
    // SAFETY: a valid pointer to a local; failing only means slower crashes.
    unsafe { libc::setrlimit(libc::RLIMIT_CORE, &raw const none) };
    // SAFETY: plain integer arguments, then a pointer to a filter program that lives until the call returns.
    let ok = unsafe {
        libc::prctl(libc::PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0) == 0
            && libc::prctl(libc::PR_SET_SECCOMP, libc::SECCOMP_MODE_FILTER, &raw const prog) == 0
    };
    if ok { Ok(()) } else { Err(io::Error::last_os_error()) }
}

pub const LOCKED_DOWN: bool = cfg!(all(target_os = "linux", target_arch = "x86_64"));

/// `blood-anything __host LIB SIGNATURE RECORDS`: serves requests on stdin until it closes.
pub fn serve(args: &[String]) -> Res<()> {
    let [lib, sig, records, stack_kb] = args else { return Err(usage("__host is started by the tool itself".into())) };
    let records: Map<String, Json> = serde_json::from_str(records).map_err(|e| usage(e.to_string()))?;
    let sig = Signature::parse(sig, &records, "port")?;
    // Never unloaded: on Windows that ends the process with an access violation once Blood has used its heap.
    let port = std::mem::ManuallyDrop::new(Loaded::open(Path::new(lib)).map_err(|e| failed(format!("cannot load {lib}: {e}")))?);
    let kb: usize = stack_kb.parse().map_err(|_| usage("bad stack size".into()))?;
    // Reading and writing use this stack as well, which only makes the check stricter.
    std::thread::scope(|scope| {
        let thread = std::thread::Builder::new().stack_size(kb << 10).spawn_scoped(scope, || answer_all(&port, &sig));
        let done = thread.map_err(|e| failed(format!("no thread with {kb} kB of stack: {e}")))?.join();
        done.unwrap_or_else(|_| Err(failed("the thread that calls the port died".into())))
    })
}

fn answer_all(port: &Loaded, sig: &Signature) -> Res<()> {
    let mut out = vec![0; 4096];
    // In a new thread, Blood's runtime reads its settings from /proc at the first call. A call without cases gets
    // that done before the lockdown and runs nothing of the port.
    port.call(0, &[], &mut out).map_err(|e| failed(format!("the library does not start: {e}")))?;
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    lock_down().map_err(|e| failed(format!("cannot restrict the port's system calls: {e}")))?;
    let (mut stdin, mut stdout) = (io::stdin().lock(), io::stdout().lock());
    let mut head = [0; 13];
    while stdin.read_exact(&mut head).is_ok() {
        let count = u32::from_le_bytes([head[1], head[2], head[3], head[4]]);
        let reps = u32::from_le_bytes([head[5], head[6], head[7], head[8]]);
        let len = u32::from_le_bytes([head[9], head[10], head[11], head[12]]);
        let mut input = vec![0; len as usize];
        stdin.read_exact(&mut input).map_err(|e| failed(e.to_string()))?;
        let result = if head[0] == Op::Call as u8 {
            port.call(u64::from(count), &input, &mut out).map(|n| (0, n))
        } else {
            time(port, sig, head[0], count, reps, &input, &mut out)
        };
        let (status, ns, body) = match &result {
            Ok((ns, n)) => (0u8, *ns, &out[..*n]),
            Err(msg) => (1, 0, msg.as_bytes()),
        };
        let mut frame = vec![status];
        frame.extend_from_slice(&ns.to_le_bytes());
        frame.extend_from_slice(&(body.len() as u32).to_le_bytes());
        frame.extend_from_slice(body);
        stdout.write_all(&frame).and_then(|()| stdout.flush()).map_err(|e| failed(e.to_string()))?;
    }
    Ok(())
}

fn pack(sig: &Signature, args: &[Value], buf: &mut Vec<u8>) {
    args.iter().zip(&sig.args).for_each(|(v, (_, t))| v.pack(t, buf));
}

/// Times what a Rust caller does: pack the arguments, call, unpack the results. `out` ends with the last results.
fn time(port: &Loaded, sig: &Signature, op: u8, count: u32, reps: u32, input: &[u8], out: &mut Vec<u8>) -> Result<(u64, usize), String> {
    let mut rest = input;
    let mut cases: Vec<Vec<Value>> = Vec::new();
    for _ in 0..count {
        let case = sig.args.iter().map(|(_, t)| Value::unpack(&mut rest, t)).collect::<Option<_>>();
        cases.push(case.ok_or("the timing cases do not decode")?);
    }
    let read = |bytes: &[u8]| {
        let mut rest = bytes;
        let v = Value::unpack(&mut rest, &sig.ret);
        std::hint::black_box(&v);
        v.map(|_| bytes.len() - rest.len()).ok_or("the port's result does not decode")
    };
    let mut buf = Vec::new();
    let mut last = 0;
    let start = Instant::now();
    if op == Op::Empty as u8 {
        for _ in 0..reps {
            port.call(0, &[], out)?;
        }
    } else if op == Op::Batch as u8 {
        for _ in 0..reps {
            buf.clear();
            cases.iter().for_each(|c| pack(sig, c, &mut buf));
            last = port.call(u64::from(count), &buf, out)?;
            let mut at = 0;
            for _ in 0..count {
                at += read(&out[at..last])?;
            }
        }
    } else {
        for _ in 0..reps {
            for c in &cases {
                buf.clear();
                pack(sig, c, &mut buf);
                let n = port.call(1, &buf, out)?;
                read(&out[..n])?;
            }
        }
    }
    Ok((start.elapsed().as_nanos() as u64, last))
}

// ---- in the tool ----

type Frame = (u8, u64, Vec<u8>);

fn read_frame(r: &mut BufReader<ChildStdout>) -> io::Result<Frame> {
    let mut head = [0; 13];
    r.read_exact(&mut head)?;
    let ns = u64::from_le_bytes([head[1], head[2], head[3], head[4], head[5], head[6], head[7], head[8]]);
    let len = u32::from_le_bytes([head[9], head[10], head[11], head[12]]);
    if head[0] > 1 || len > 1 << 30 {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "wrote something of its own to standard output"));
    }
    let mut body = vec![0; len as usize];
    r.read_exact(&mut body)?;
    Ok((head[0], ns, body))
}

pub struct Port<'a> {
    project: &'a Project,
    lib: PathBuf,
    peer: Option<Peer<Frame>>,
    /// Standard error of a program's runs so far.
    heard: String,
    ran: bool,
}

impl<'a> Port<'a> {
    pub fn start(project: &'a Project, lib: &Path) -> Port<'a> {
        Port { project, lib: lib.to_path_buf(), peer: None, heard: String::new(), ran: false }
    }

    pub fn ask(&mut self, op: Op, cases: &[&[Value]], reps: u32) -> Result<(u64, Vec<u8>), Fault> {
        let mut peer = match self.peer.take() {
            Some(p) => p,
            None => self.launch().map_err(|e| Fault::NotStarted(e.to_string()))?,
        };
        let mut input = Vec::new();
        cases.iter().for_each(|c| pack(&self.project.sig, c, &mut input));
        let mut frame = vec![op as u8];
        frame.extend_from_slice(&(cases.len() as u32).to_le_bytes());
        frame.extend_from_slice(&reps.to_le_bytes());
        frame.extend_from_slice(&(input.len() as u32).to_le_bytes());
        frame.extend_from_slice(&input);
        // A failed peer is dropped here, and the next case gets a new process.
        let (status, ns, body) = peer.ask(&frame, self.project.timeout).map_err(Fault::Died)?;
        self.peer = Some(peer);
        if status == 0 { Ok((ns, body)) } else { Err(Fault::Trap(String::from_utf8_lossy(&body).into_owned())) }
    }

    fn launch(&self) -> io::Result<Peer<Frame>> {
        let mut cmd = Command::new(std::env::current_exe()?);
        cmd.arg("__host").arg(&self.lib).arg(&self.project.sig_text).arg(json!(self.project.records).to_string());
        cmd.arg(self.project.recursion_stack_kb.unwrap_or(1024).to_string());
        // With a second heap, the C library reads /proc when it gives memory back, which the lockdown would punish.
        cmd.env("MALLOC_ARENA_MAX", "1");
        let mut peer = Peer::start(cmd, read_frame)?;
        // A call without cases runs nothing of the port. It takes the start-up out of the first real answer,
        // so that an endless loop is still found within the project's own limit.
        let mut hello = vec![Op::Call as u8];
        hello.extend_from_slice(&[0; 12]);
        peer.ask(&hello, self.project.timeout).map_err(io::Error::other)?;
        Ok(peer)
    }

    /// What the code has written to standard error since it was started.
    pub fn listen(&mut self) -> String {
        std::mem::take(&mut self.heard) + &self.peer.take().map(Peer::listen).unwrap_or_default()
    }

    pub fn answer(&mut self, args: &[Value]) -> Result<Value, Fault> {
        if self.project.kind == Kind::Program {
            // A virus scanner looks at a new program before its first run, which is not the program being slow.
            let extra = if std::mem::replace(&mut self.ran, true) { Duration::ZERO } else { START };
            return program::run(self.project, &self.lib, args, extra, &mut self.heard);
        }
        let (_, bytes) = self.ask(Op::Call, &[args], 0)?;
        let mut v = decode(&bytes, 1, &self.project.sig.ret).ok_or_else(|| Fault::Trap("the result does not decode".into()))?;
        Ok(v.remove(0))
    }
}

pub fn decode(mut bytes: &[u8], count: usize, ty: &Type) -> Option<Vec<Value>> {
    let v = (0..count).map(|_| Value::unpack(&mut bytes, ty)).collect::<Option<Vec<_>>>()?;
    bytes.is_empty().then_some(v)
}
