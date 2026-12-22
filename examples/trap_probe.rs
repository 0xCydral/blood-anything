//! Calls the plain exports of `examples/trap_probe` from Rust.
//!
//! `trap_probe LIB` times calls and survives traps; `trap_probe LIB deep N` tries to exhaust the stack.

use libloading::{Library, Symbol};
use std::ffi::{CStr, c_char};
use std::hint::black_box;
use std::time::Instant;

type Trap = unsafe extern "C" fn() -> i32;
type Text = unsafe extern "C" fn() -> *const c_char;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    let path = args.get(1).ok_or("usage: trap_probe LIB [deep N]")?;
    // SAFETY: the signatures below are the ones in the library's generated C header.
    unsafe {
        let lib = Library::new(path)?;
        let add: Symbol<unsafe extern "C" fn(u64, u64) -> u64> = lib.get(b"probe_add\0")?;
        let sum: Symbol<unsafe extern "C" fn(*const f64, usize) -> f64> = lib.get(b"probe_sum\0")?;
        let index: Symbol<unsafe extern "C" fn(*const f64, usize, u64) -> f64> = lib.get(b"probe_index\0")?;
        let divide: Symbol<unsafe extern "C" fn(u64, u64) -> u64> = lib.get(b"probe_divide\0")?;
        let with_heap: Symbol<unsafe extern "C" fn(u64) -> u64> = lib.get(b"probe_trap_with_heap\0")?;
        let deep: Symbol<unsafe extern "C" fn(u64) -> u64> = lib.get(b"probe_deep\0")?;
        let trapped: Symbol<Trap> = lib.get(b"blood_cdylib_last_trap\0")?;
        let code: Symbol<Trap> = lib.get(b"blood_last_trap_code\0")?;
        let text: Symbol<Text> = lib.get(b"blood_last_trap_msg\0")?;
        let state = || {
            let p = text();
            let msg = if p.is_null() { "".into() } else { CStr::from_ptr(p).to_string_lossy() };
            format!("trapped={} code={} message={:?}", trapped(), code(), msg.lines().next().unwrap_or(""))
        };

        if let Some(n) = args.get(3) {
            println!("deep({n}) returned {}; {}", deep(n.parse()?), state());
            println!("process still alive; add(2, 3) = {}", add(2, 3));
            return Ok(());
        }

        let xs = [1.0, 2.0, 3.5];
        println!("add(2, 3) = {}; {}", add(2, 3), state());
        println!("sum = {}; {}", sum(xs.as_ptr(), 3), state());
        println!("overflow: add(MAX, 1) = {}; {}", add(u64::MAX, 1), state());
        println!("bounds: index(3 items, 9) = {}; {}", index(xs.as_ptr(), 3, 9), state());
        println!("division: divide(1, 0) = {}; {}", divide(1, 0), state());
        println!("after the traps: add(2, 3) = {}; {}", add(2, 3), state());

        let add_fn = *add;
        let trap_fn = *trapped;
        let other = std::thread::spawn(move || (add_fn(u64::MAX, 1), trap_fn())).join().map_err(|_| "thread died")?;
        println!("on another thread: result {}, trapped={}; this thread: trapped={}", other.0, other.1, trapped());

        let best = |reps: u32, f: &mut dyn FnMut(u32)| {
            let mut ns: Vec<f64> = (0..11).map(|_| { let t = Instant::now(); f(reps); t.elapsed().as_nanos() as f64 / f64::from(reps) }).collect();
            ns.sort_by(f64::total_cmp);
            ns[5]
        };
        println!("one add call: {:.2} ns", best(5_000_000, &mut |r| for i in 0..r { black_box(add(u64::from(i), 1)); }));
        println!("the same with the trap check after it: {:.2} ns", best(5_000_000, &mut |r| for i in 0..r { black_box((add(u64::from(i), 1), trapped())); }));
        for n in [1usize, 16, 256, 4096] {
            let v = vec![1.25; n];
            let ns = best((2_000_000 / n as u32).max(500), &mut |r| for _ in 0..r { black_box(sum(black_box(v.as_ptr()), n)); });
            println!("sum of {n} floats: {ns:.1} ns, {:.2} ns per float", ns / n as f64);
        }
        println!("a call that traps: {:.0} ns", best(20_000, &mut |r| for _ in 0..r { black_box(add(u64::MAX, 1)); }));
        println!("a call that traps while it owns 8 kB: {:.0} ns", best(2_000, &mut |r| for _ in 0..r { black_box(with_heap(1000)); }));
        for _ in 0..200_000 { black_box(with_heap(1000)); }
        println!("200,000 such traps later the process is alive{}", memory());
    }
    Ok(())
}

#[cfg(target_os = "linux")]
fn memory() -> String {
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    status.lines().find(|l| l.starts_with("VmRSS")).map_or(String::new(), |l| format!(" and uses {}", l.replace("VmRSS:", "").trim()))
}

#[cfg(not(target_os = "linux"))]
fn memory() -> String {
    let out = std::process::Command::new("tasklist").args(["/FI", &format!("PID eq {}", std::process::id()), "/FO", "CSV", "/NH"]).output();
    out.map(|o| format!(" and uses {}", String::from_utf8_lossy(&o.stdout).trim())).unwrap_or_default()
}
