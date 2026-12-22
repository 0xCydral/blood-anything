//! `blood-anything`: ports one pure function to Blood and checks the port against the program it replaces.

mod blood;
mod calls;
mod checks;
mod guide;
mod host;
mod inputs;
mod original;
mod peer;
mod project;
mod selftest;
mod types;

use project::{COMPILER, CONFIG, Project};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// Why a command ended without a pass.
#[derive(Debug)]
pub enum Stop {
    /// A check failed or could not be made: exit code 1.
    Failed(String),
    /// The command line or the project file is wrong: exit code 2.
    Usage(String),
    /// There is no usable Blood compiler: exit code 3.
    NoCompiler(String),
}

pub type Res<T> = Result<T, Stop>;

pub fn failed(s: String) -> Stop {
    Stop::Failed(s)
}

pub fn usage(s: String) -> Stop {
    Stop::Usage(s)
}

const HELP: &str = "\
blood-anything [-C DIR] COMMAND

  doctor                    look for the compiler, a linker and the original
  init NAME SIGNATURE       write a project, for example: init add '(a: u64, b: u64) -> u64'
  record                    ask the original for answers and lock them
  build [--windows DIR]     blood check, blood test, blood build; also a bundle of Windows objects
  link --bundle DIR         on Windows: link such a bundle into a DLL, without a Blood compiler
  diff                      compare the port with the recording
  fuzz [--count N] [--seed N]   compare on fresh inputs
  bench                     time the original and the port, bridge included
  gate [--seed N] [--bundle DIR]
                            every check, from a fresh build or a bundle; the only command that says PASS
  selftest [--only NAME] [--keep]   one honest port must pass and every cheat must be refused
  guide [PAGE]              pages that teach a coding agent Blood and porting

Exit codes: 0 passed, 1 a check failed or could not be made, 2 wrong usage, 3 no Blood compiler.";

fn init(dir: &Path, name: &str, signature: &str) -> Res<()> {
    if dir.join(CONFIG).exists() || dir.join("port").exists() {
        return Err(usage(format!("{} already holds a project", dir.display())));
    }
    if !types::is_name(name) {
        return Err(usage(format!("`{name}` is not a function name (lower case, digits, _)")));
    }
    let sig = types::Signature::parse(signature, &serde_json::Map::new())?;
    let config = serde_json::json!({
        "name": name, "signature": signature,
        "original": {"command": ["python3", "original.py"], "files": ["original.py"]},
        "domain": {}, "floats": "exact", "cases": 300, "held_out": 2000, "min_speedup": 1.3,
    });
    project::write(&dir.join(CONFIG), &format!("{config:#}\n"))?;
    project::write(&dir.join("port/package.blood"), blood::PORT_MANIFEST)?;
    let args: Vec<String> = sig.args.iter().map(|(n, t)| format!("{n}: {}", t.blood_param())).collect();
    let port = format!("namespace port\n\npub fn {name}({}) -> {} {{\n    TODO write the port\n}}\n", args.join(", "), sig.ret.blood_owned());
    project::write(&dir.join("port/src/port.blood"), &port)?;
    project::write(&dir.join("port/src/port_tests.blood"), &format!("namespace port\n\ntest \"{name} works\" {{\n    TODO write one test; `blood test` refuses a port without any\n}}\n"))?;
    println!("wrote {CONFIG} and port/ in {}", dir.display());
    println!("next: point \"original\" at your program, then `blood-anything record`");
    Ok(())
}

fn doctor(dir: &Path) -> Res<()> {
    let mut problems = Vec::new();
    let project = Project::load(dir);
    let wanted = project.as_ref().map_or(COMPILER, |p| p.compiler.as_str());
    let compiler = blood::Compiler::find(wanted);
    match &compiler {
        Ok(c) => println!("ok       compiler  {}", c.describe()),
        Err(Stop::NoCompiler(e) | Stop::Failed(e) | Stop::Usage(e)) => println!("MISSING  compiler  {e}"),
    }
    let cc = std::env::var("BLOOD_CC").unwrap_or_else(|_| "clang".into());
    match std::process::Command::new(&cc).arg("--version").output() {
        Ok(o) if o.status.success() => println!("ok       clang     {}", String::from_utf8_lossy(&o.stdout).lines().next().unwrap_or("")),
        _ => {
            println!("MISSING  clang     `{cc}` does not run; Blood needs Clang 16 or newer to link");
            problems.push("clang");
        }
    }
    match &project {
        Ok(p) => {
            let mut maker = inputs::Maker { sig: &p.sig, domain: &p.domain, literals: &Default::default(), rng: inputs::Rng(1) };
            let case = maker.case();
            match original::Original::start(p).and_then(|mut o| o.answer(&case)) {
                Ok(_) => println!("ok       original  answers"),
                Err(Stop::Failed(e) | Stop::Usage(e) | Stop::NoCompiler(e)) => {
                    println!("BROKEN   original  {e}");
                    problems.push("original");
                }
            }
        }
        Err(Stop::Usage(e) | Stop::Failed(e) | Stop::NoCompiler(e)) => println!("-        original  not checked: {e}"),
    }
    println!("{}       lockdown  {}", if host::LOCKED_DOWN { "ok" } else { "- " }, if host::LOCKED_DOWN { "the port cannot open files, use the network or start programs while it is checked" } else { "not available here, only on Linux x86-64" });
    compiler?;
    if problems.is_empty() { Ok(()) } else { Err(failed(format!("not ready: {}", problems.join(", ")))) }
}

fn random_seed() -> u64 {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    inputs::Rng(now.map_or(1, |d| d.as_nanos() as u64)).next() >> 16
}

fn run(args: &[String]) -> Res<()> {
    let (dir, args) = match args {
        [flag, dir, rest @ ..] if flag == "-C" => (PathBuf::from(dir), rest),
        _ => (PathBuf::from("."), args),
    };
    let Some((command, rest)) = args.split_first() else {
        println!("{HELP}");
        return Ok(());
    };
    if command == "__host" {
        return host::serve(rest);
    }
    // Flags are read strictly: a mistyped one must not quietly fall back to a default.
    let allowed: &[&str] = match command.as_str() {
        "fuzz" => &["--count", "--seed"],
        "gate" => &["--seed", "--bundle"],
        "build" => &["--windows"],
        "link" => &["--bundle"],
        "selftest" => &["--only", "--keep"],
        _ => &[],
    };
    let (mut flags, mut words, mut it) = (Vec::new(), Vec::new(), rest.iter());
    while let Some(a) = it.next() {
        if !a.starts_with("--") {
            words.push(a.as_str());
        } else if !allowed.contains(&a.as_str()) {
            return Err(usage(format!("`{command}` has no flag {a}")));
        } else if a == "--keep" {
            flags.push(("--keep", ""));
        } else {
            flags.push((a.as_str(), it.next().ok_or_else(|| usage(format!("{a} needs a value")))?.as_str()));
        }
    }
    if command == "guide" && words.len() < 2 {
        return guide::print(words.first().copied());
    }
    if command != "init" && !words.is_empty() {
        return Err(usage(format!("`{command}` takes no {:?}", words[0])));
    }
    let flag = |name: &str| flags.iter().find(|f| f.0 == name).map(|f| f.1);
    let number = |name: &str| flag(name).map(|v| v.parse::<u64>().map_err(|_| usage(format!("{name} needs a whole number")))).transpose();
    let seed = number("--seed")?.unwrap_or_else(random_seed);
    match command.as_str() {
        "help" | "--help" | "-h" => {
            println!("{HELP}");
            Ok(())
        }
        "doctor" => doctor(&dir),
        "init" => match words[..] {
            [name, signature] => init(&dir, name, signature),
            _ => Err(usage("init needs a name and a signature".into())),
        },
        "record" => checks::record(&Project::load(&dir)?),
        "build" => checks::build_command(&Project::load(&dir)?, flag("--windows").map(Path::new)),
        "link" => {
            let bundle = flag("--bundle").ok_or_else(|| usage("link needs --bundle DIR".into()))?;
            checks::link_command(&Project::load(&dir)?, Path::new(bundle))
        }
        "diff" => checks::diff(&Project::load(&dir)?),
        "fuzz" => {
            let p = Project::load(&dir)?;
            let count = number("--count")?.map_or(p.held_out, |n| n as usize);
            checks::fuzz(&p, count, seed)
        }
        "bench" => checks::bench(&Project::load(&dir)?),
        "gate" => checks::gate(&Project::load(&dir)?, flag("--bundle").map(Path::new), seed),
        "selftest" => selftest::run(flag("--only"), flag("--keep").is_some()),
        _ => Err(usage(format!("unknown command `{command}`\n\n{HELP}"))),
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (code, text) = match run(&args) {
        Ok(()) => return ExitCode::SUCCESS,
        Err(Stop::Failed(s)) => (1, s),
        Err(Stop::Usage(s)) => (2, s),
        Err(Stop::NoCompiler(s)) => (3, s),
    };
    eprintln!("blood-anything: {text}");
    ExitCode::from(code)
}
