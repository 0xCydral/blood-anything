//! Runs a Blood program once per input: its arguments, its standard input and the files in its folder go in,
//! its standard output, its exit code and the files it leaves come out.

use crate::host::Fault;
use crate::project::Project;
use crate::types::Value;
use std::io::{Read, Write};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

/// Standard error kept over many runs. More than this says nothing new.
const HEARD: usize = 16 << 20;

/// Whether a file of that name can lie in the program's folder on every system.
pub fn is_file_name(s: &str) -> bool {
    let plain = s.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | ' '));
    let stem = s.split('.').next().unwrap_or_default().to_ascii_lowercase();
    let device = matches!(stem.as_str(), "con" | "prn" | "aux" | "nul") || (stem.len() == 4 && (stem.starts_with("com") || stem.starts_with("lpt")));
    plain && !device && s.len() <= 60 && !s.is_empty() && !s.starts_with(['.', ' ', '-']) && !s.ends_with(['.', ' '])
}

/// Text in which no word is a path that leaves the folder: no `/` or `\` at the start of one, no `C:`, no `..`. A program can
/// take a path from its input as well as from its arguments. `12:30` and `a/b` stay.
fn inside_only(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        let mut before = out.chars().rev();
        let last = before.next();
        let drop = match c {
            '/' | '\\' => !last.is_some_and(|l| l.is_alphanumeric() || l == '_' || l == '-'),
            ':' => last.is_some_and(|l| l.is_ascii_alphabetic()) && !before.next().is_some_and(char::is_alphanumeric),
            '.' => last == Some('.'),
            _ => c == '\0',
        };
        if !drop {
            out.push(c);
        }
    }
    out
}

/// Makes a generated input harmless. A program that is told to write a file writes it, so no made-up argument may
/// name a place outside the folder it runs in.
pub fn tidy(case: &mut [Value]) {
    let [Value::List(args), stdin, Value::List(files)] = case else { return };
    let harmless = |v: &mut Value| {
        if let Value::Str(s) = v {
            *s = inside_only(s);
        }
    };
    harmless(stdin);
    for a in args.iter_mut() {
        if let Value::Str(s) = a {
            s.retain(|c| !matches!(c, '/' | '\\' | ':' | '\0'));
            while s.contains("..") {
                *s = s.replace("..", ".");
            }
        }
    }
    for f in files.iter_mut() {
        if let Value::Record(r) = f {
            r[1..].iter_mut().for_each(harmless);
        }
    }
    let mut seen = std::collections::HashSet::new();
    files.retain(|f| matches!(f, Value::Record(r) if matches!(&r[0], Value::Str(n) if is_file_name(n) && seen.insert(n.to_lowercase()))));
}

/// Files that could not be read at once after a run, in the order it happened.
static HELD: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// What a report has to say about files that were read again.
pub fn read_again() -> Option<String> {
    let held = HELD.lock().ok()?;
    let names: std::collections::BTreeSet<&str> = held.iter().map(String::as_str).collect();
    let some: Vec<&str> = names.iter().copied().take(5).collect();
    (!held.is_empty()).then(|| {
        format!("why another program held a file the tested one had left: read again {} times ({}{})", held.len(), some.join(", "), if names.len() > 5 { ", .." } else { "" })
    })
}

fn files_in(dir: &Path, prefix: &str, out: &mut Vec<(String, Vec<u8>)>) -> std::io::Result<()> {
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let name = format!("{prefix}{}", entry.file_name().to_string_lossy());
        if entry.file_type()?.is_dir() {
            files_in(&entry.path(), &format!("{name}/"), out)?;
        } else {
            // On Windows a virus scanner can hold a file for a moment after it was written.
            // Only the reading is repeated, never the program, and the report says that it happened.
            let mut tries = 0;
            let bytes = loop {
                match std::fs::read(entry.path()) {
                    Err(_) if cfg!(windows) && tries < 40 => {
                        tries += 1;
                        std::thread::sleep(Duration::from_millis(25));
                    }
                    other => break other?,
                }
            };
            if tries > 0
                && let Ok(mut held) = HELD.lock()
            {
                held.push(name.clone());
            }
            out.push((name, bytes));
        }
    }
    Ok(())
}

struct Ended {
    code: Option<i32>,
    how: String,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
}

fn start(exe: &Path, dir: &Path, args: &[&str], stdin: &str, limit: Duration) -> std::io::Result<Option<Ended>> {
    let mut cmd = Command::new(exe);
    // Nothing of this machine's settings may decide an answer. Windows itself needs one of them.
    cmd.args(args).current_dir(dir).env_clear();
    if let Some(root) = std::env::var_os("SystemRoot") {
        cmd.env("SystemRoot", root);
    }
    let mut child = cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()?;
    let (mut to, mut from, mut err) = (child.stdin.take(), child.stdout.take(), child.stderr.take());
    std::thread::scope(|scope| {
        scope.spawn(move || {
            if let Some(mut to) = to.take() {
                // A program that does not read its input is no error.
                let _ = to.write_all(stdin.as_bytes());
            }
        });
        fn all(pipe: &mut Option<impl Read>) -> Vec<u8> {
            let mut v = Vec::new();
            if let Some(p) = pipe {
                let _ = p.read_to_end(&mut v);
            }
            v
        }
        let stdout = scope.spawn(move || all(&mut from));
        let stderr = scope.spawn(move || all(&mut err));
        let begin = Instant::now();
        let status = loop {
            if let Some(s) = child.try_wait()? {
                break Some(s);
            }
            if begin.elapsed() > limit {
                let _ = child.kill();
                let _ = child.wait();
                break None;
            }
            std::thread::sleep(Duration::from_micros(500));
        };
        let (stdout, stderr) = (stdout.join().unwrap_or_default(), stderr.join().unwrap_or_default());
        Ok(status.map(|s| Ended { code: s.code(), how: s.to_string(), stdout, stderr }))
    })
}

pub fn run(p: &Project, exe: &Path, args: &[Value], extra: Duration, heard: &mut String) -> Result<Value, Fault> {
    static RUNS: AtomicUsize = AtomicUsize::new(0);
    let exe = &std::path::absolute(exe).map_err(|e| Fault::NotStarted(e.to_string()))?;
    let not_started = |e: std::io::Error| Fault::NotStarted(e.to_string());
    let dir = p.work().join("run").join(format!("{}-{}", std::process::id(), RUNS.fetch_add(1, Ordering::Relaxed)));
    std::fs::create_dir_all(&dir).map_err(not_started)?;
    let answer = (|| {
        let [Value::List(words), Value::Str(stdin), Value::List(files)] = args else {
            return Err(Fault::NotStarted("the input is not arguments, standard input and files".into()));
        };
        for f in files {
            if let Value::Record(r) = f
                && let [Value::Str(name), Value::Str(content)] = &r[..]
            {
                std::fs::write(dir.join(name), content).map_err(not_started)?;
            }
        }
        let words: Vec<&str> = words.iter().filter_map(|w| if let Value::Str(s) = w { Some(s.as_str()) } else { None }).collect();
        let ended = start(exe, &dir, &words, stdin, p.timeout + extra).map_err(not_started)?;
        let Some(e) = ended else { return Err(Fault::Died(format!("gave no answer within {} s", (p.timeout + extra).as_secs_f32()))) };
        let said = String::from_utf8_lossy(&e.stderr).into_owned();
        if heard.len() < HEARD {
            heard.push_str(&said);
        }
        if let Some(line) = said.lines().find(|l| l.starts_with("blood trap:") || l.starts_with("blood failure:")) {
            return Err(Fault::Trap(line.replacen("blood trap: ", "", 1)));
        }
        let code = e.code.ok_or_else(|| Fault::Died(format!("ended: {}", e.how)))?;
        // Windows gives a crash as an exit code no program chooses.
        if cfg!(windows) && !(-255..=255).contains(&code) {
            return Err(Fault::Died(format!("ended: {}", e.how)));
        }
        let text = |what: &str, bytes: Vec<u8>| String::from_utf8(bytes).map(Value::Str).map_err(|_| Fault::Died(format!("wrote {what} that is not text")));
        let mut left = Vec::new();
        files_in(&dir, "", &mut left).map_err(|e| Fault::Died(format!("left files that cannot be read: {e}")))?;
        left.sort();
        let left = left.into_iter().map(|(n, b)| Ok(Value::Record(vec![Value::Str(n), text("a file", b)?]))).collect::<Result<_, Fault>>()?;
        Ok(Value::Record(vec![text("output", e.stdout)?, Value::Int(code.into()), Value::List(left)]))
    })();
    let _ = std::fs::remove_dir_all(&dir);
    answer
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(windows)]
    #[test]
    fn a_file_that_was_held_is_read_again_and_told() {
        use std::os::windows::fs::OpenOptionsExt;
        let dir = std::env::temp_dir().join(format!("blood-anything-held-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("held.txt"), "x").unwrap();
        let hold = std::fs::OpenOptions::new().read(true).share_mode(0).open(dir.join("held.txt")).unwrap();
        let wait = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(120));
            drop(hold);
        });
        let mut out = Vec::new();
        files_in(&dir, "", &mut out).unwrap();
        wait.join().unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(out, [("held.txt".to_string(), b"x".to_vec())]);
        assert!(read_again().is_some_and(|t| t.contains("1 times (held.txt)")));
    }

    #[test]
    fn made_up_inputs_stay_inside_the_folder() {
        let s = |s: &str| Value::Str(s.into());
        let f = |n: &str| Value::Record(vec![s(n), s("x")]);
        let mut case = vec![Value::List(vec![s("../../etc/passwd"), s("C:\\x"), s("....a")]), s("/in/../put C:\\x \"/etc/x\" 12:30 a/b"), Value::List(vec![f("a.txt"), f("../b"), f("A.txt"), f("nul.txt"), f("")])];
        tidy(&mut case);
        let shown = format!("{case:?}");
        assert_eq!(shown, format!("{:?}", vec![Value::List(vec![s(".etcpasswd"), s("Cx"), s(".a")]), s("in/.put C\\x \"etc/x\" 12:30 a/b"), Value::List(vec![f("a.txt")])]));
        for path in ["/etc/passwd", "C:\\Windows", "c:/x", "../up", "a/../../up", "\\\\host\\share", "=/etc/x", "file:///etc/x"] {
            let left = inside_only(path);
            assert!(!left.starts_with(['/', '\\']) && !left.contains("..") && !left.contains(":/") && !left.contains(":\\") && !left.contains("=/"), "{path}: {left}");
        }
    }
}
