//! `blood-anything`: writes new Blood code or ports a function to Blood, and checks the result: new code against
//! examples and rules written before it, a port against the program it replaces.

mod blood;
mod calls;
mod checks;
mod diagnose;
mod guide;
mod hints;
mod host;
mod inputs;
mod newcode;
mod original;
mod peer;
mod plant;
mod program;
mod project;
mod report;
mod selftest;
mod types;

use project::{COMPILER, CONFIG, Kind, Project};
use report::{Check, Report, command as command_line};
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
blood-anything [-C DIR] [--json] COMMAND     write or port Blood code and check it

  next                      where the project stands and the one thing to do now
  guide [PAGE]              pages that teach a coding agent this tool, Blood and porting
  doctor                    look for the compiler, Clang and the original, and say how to get what is missing
  build                     blood check, test and build
  gate [--seed N]           every check, from a fresh build; only this says PASS
  selftest [--only NAME] [--keep]  honest projects must pass and every cheat must be refused

New code, judged by examples and rules that you write before it:
  new NAME --kind library SIGNATURE [--record 'Line=sku: str, price: f64']
  new NAME --kind program   both write the folder NAME, which compiles at once
  lock                      lock the new examples, and note which of them the code fails now
  diff                      run the examples
  fuzz [--count N] [--seed N]    the rules, on fresh inputs

A port, judged by the program it replaces:
  new NAME --kind port SIGNATURE   or `init NAME SIGNATURE` in the folder itself
  record                    ask the original for answers and lock them
  diff                      compare the port with the recording
  fuzz [--count N] [--seed N]    compare on fresh inputs
  bench                     time the original and the port, bridge included
  build --windows DIR       also a bundle of Windows objects
  link --bundle DIR         on Windows: link such a bundle into a DLL, without a Blood compiler
  gate --bundle DIR         check such a bundle

Exit codes: 0 fine, 1 a check failed or could not be made, 2 wrong usage, 3 no Blood compiler.";

fn init(dir: &Path, name: &str, signature: &str) -> Res<Report> {
    if dir.join(CONFIG).exists() || dir.join("port").exists() {
        return Err(usage(format!("{} already holds a project", dir.display())));
    }
    if !types::is_name(name) {
        return Err(usage(format!("`{name}` is not a function name (lower case, digits, _)")));
    }
    let sig = types::Signature::parse(signature, &serde_json::Map::new(), "port")?;
    let config = serde_json::json!({
        "name": name, "signature": signature,
        "original": {"command": ["python3", "original.py"], "windows_command": ["python", "original.py"], "files": ["original.py"]},
        "domain": {}, "floats": "exact", "cases": 300, "held_out": 2000, "min_speedup": 1.3,
    });
    project::write(&dir.join(CONFIG), &format!("{config:#}\n"))?;
    project::write(&dir.join("port/package.blood"), &blood::manifest(Kind::Port, "port"))?;
    let args: Vec<String> = sig.args.iter().map(|(n, t)| format!("{n}: {}", t.blood_param())).collect();
    let port = format!("namespace port\n\npub fn {name}({}) -> {} {{\n    TODO write the port\n}}\n", args.join(", "), sig.ret.blood_owned());
    project::write(&dir.join("port/src/port.blood"), &port)?;
    project::write(&dir.join("port/src/port_tests.blood"), &format!("namespace port\n\ntest \"{name} works\" {{\n    TODO write one test; `blood test` refuses a port without any\n}}\n"))?;
    // The project may live in any repository. Its files are hashed, so Git must not change their line ends.
    project::write(&dir.join(".gitignore"), ".work/\n.blood/\n__pycache__/\n")?;
    project::write(&dir.join(".gitattributes"), "* text=auto eol=lf\n")?;
    let mut r = Report::new().say(format!("wrote {CONFIG} and port/ in {}; `blood-anything guide` explains the steps, `guide blood` the language", dir.display()));
    let step = checks::next_step(dir);
    (r.todo, r.next) = (step.1, step.2);
    Ok(r)
}

fn doctor(dir: &Path) -> Res<Report> {
    let project = Project::load(dir);
    let wanted = project.as_ref().map_or(COMPILER, |p| p.compiler.as_str());
    let mut list = Vec::new();
    let mut no_compiler = false;
    list.push(match blood::Compiler::find(wanted) {
        Ok(c) => Check::new("compiler", true, c.describe()),
        Err(Stop::NoCompiler(e) | Stop::Failed(e) | Stop::Usage(e)) => {
            no_compiler = true;
            let fix = if cfg!(windows) {
                "Blood 0.0.19 has no Windows release: build a native compiler once, or build the port on Linux and check it here; `blood-anything guide windows` has both. If you have one, set BLOOD to its blood.exe and BLOOD_CC to clang.exe"
            } else if !host::LOCKED_DOWN || wanted != COMPILER {
                "Install it and set BLOOD to the path of its `blood` binary"
            } else {
                blood::INSTALL
            };
            Check::not_run("compiler", &e.replace('\n', " ")).fix(fix)
        }
    });
    if cfg!(windows) {
        list.push(match blood::find_linker() {
            Ok((linker, _)) => Check::new("linker", true, linker.display().to_string()),
            Err(Stop::Failed(e) | Stop::Usage(e) | Stop::NoCompiler(e)) => {
                Check::new("linker", false, e).fix("Install the Visual Studio 2022 Build Tools with \"Desktop development with C++\"; `gate --bundle` links with it")
            }
        });
    }
    #[cfg(target_arch = "x86_64")]
    {
        let ok = std::is_x86_feature_detected!("avx2") && std::is_x86_feature_detected!("bmi2");
        list.push(Check::new("cpu", ok, "AVX2 and BMI2, which Blood code needs".into()));
    }
    let cc = std::env::var("BLOOD_CC").unwrap_or_else(|_| "clang".into());
    // On Windows the objects come ready made, and link.exe is enough.
    if !cfg!(windows) || !no_compiler {
        list.push(match std::process::Command::new(&cc).arg("--version").output() {
            Ok(o) if o.status.success() => Check::new("clang", true, String::from_utf8_lossy(&o.stdout).lines().next().unwrap_or("").into()),
            _ => Check::new("clang", false, format!("`{cc}` does not run")).fix(if cfg!(windows) {
                "Install LLVM 16 or newer, or set BLOOD_CC to the path of its clang.exe; lld-link.exe must be beside it"
            } else {
                "Install Clang 16 or newer: `sudo apt-get install -y clang` on Debian and Ubuntu, or set BLOOD_CC"
            }),
        });
    }
    match &project {
        Ok(p) if p.command.is_empty() => {}
        Ok(p) => {
            let mut maker = inputs::Maker { sig: &p.sig, domain: &p.domain, literals: &Default::default(), rng: inputs::Rng(1) };
            let case = maker.case();
            list.push(match original::Original::start(p).and_then(|mut o| o.answer(&case)) {
                Ok(_) => Check::new("original", true, "answers".into()),
                Err(Stop::Failed(e) | Stop::Usage(e) | Stop::NoCompiler(e)) => {
                    let mut lines = e.lines().map(String::from);
                    let mut c = Check::new("original", false, lines.next().unwrap_or_default());
                    c.log = lines.collect();
                    c.fix("It must read {\"args\": [..]} and write {\"ok\": ..}, one JSON object per line, and flush after each; \"command\" (on Windows \"windows_command\") must start it from the project folder")
                }
            });
        }
        // Being outside a project is no fault of the machine.
        Err(_) if !dir.join(CONFIG).exists() => {}
        Err(Stop::Usage(e) | Stop::Failed(e) | Stop::NoCompiler(e)) => list.push(Check::new("project", false, e.clone())),
    }
    let mut r = Report::from_checks(list);
    if !host::LOCKED_DOWN {
        r.not_tested.push("the port's system calls: they are only blocked on Linux x86-64".into());
    }
    if no_compiler {
        (r.verdict, r.exit) = ("no_compiler", 3);
    }
    Ok(r)
}

pub fn random_seed() -> u64 {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    inputs::Rng(now.map_or(1, |d| d.as_nanos() as u64)).next() >> 16
}

struct Asked {
    dir: PathBuf,
    command: String,
    words: Vec<String>,
    flags: Vec<(String, String)>,
}

/// Flags are read strictly: a mistyped one must not quietly fall back to a default.
fn parse(args: &[String]) -> Res<Asked> {
    let (dir, args) = match args {
        [flag, dir, rest @ ..] if flag == "-C" => (PathBuf::from(dir), rest),
        _ => (PathBuf::from("."), args),
    };
    let (command, rest) = args.split_first().ok_or_else(|| usage(HELP.into()))?;
    let allowed: &[&str] = match command.as_str() {
        "fuzz" => &["--count", "--seed"],
        "gate" => &["--seed", "--bundle"],
        "build" => &["--windows"],
        "link" => &["--bundle"],
        "selftest" => &["--only", "--keep"],
        "new" => &["--kind", "--record"],
        _ => &[],
    };
    let (mut flags, mut words, mut it) = (Vec::new(), Vec::new(), rest.iter());
    while let Some(a) = it.next() {
        if !a.starts_with("--") {
            words.push(a.clone());
        } else if !allowed.contains(&a.as_str()) {
            return Err(usage(format!("`{command}` has no flag {a}")));
        } else if a == "--keep" {
            flags.push((a.clone(), String::new()));
        } else {
            flags.push((a.clone(), it.next().ok_or_else(|| usage(format!("{a} needs a value")))?.clone()));
        }
    }
    if !matches!(command.as_str(), "init" | "guide" | "new") && !words.is_empty() {
        return Err(usage(format!("`{command}` takes no {:?}", words[0])));
    }
    Ok(Asked { dir, command: command.clone(), words, flags })
}

fn run(a: &Asked) -> Res<Report> {
    let flag = |name: &str| a.flags.iter().find(|f| f.0 == name).map(|f| f.1.as_str());
    let number = |name: &str| flag(name).map(|v| v.parse::<u64>().map_err(|_| usage(format!("{name} needs a whole number")))).transpose();
    let load = || Project::load(&a.dir);
    match a.command.as_str() {
        "next" => {
            let (state, todo, next) = checks::next_step(&a.dir);
            Ok(Report { todo, next, ..Report::new().say(state) })
        }
        "guide" => Ok(Report::new().say(guide::page(a.words.first().map(String::as_str))?)),
        "doctor" => doctor(&a.dir),
        "init" => match &a.words[..] {
            [name, signature] => init(&a.dir, name, signature),
            _ => Err(usage("init needs a name and a signature".into())),
        },
        "new" => {
            let (name, signature) = match &a.words[..] {
                [name] => (name, None),
                [name, signature] => (name, Some(signature.as_str())),
                _ => return Err(usage("new needs a name and, for a library or a port, a signature".into())),
            };
            let mut records = serde_json::Map::new();
            for (_, text) in a.flags.iter().filter(|f| f.0 == "--record") {
                let (name, fields) = text.split_once('=').ok_or_else(|| usage("--record looks like 'Line=sku: str, price: f64'".into()))?;
                records.insert(name.trim().into(), fields.trim().into());
            }
            match (flag("--kind"), signature) {
                (Some("library"), s) => newcode::new(&a.dir, name, Kind::Library, s, records),
                (Some("program"), s) => newcode::new(&a.dir, name, Kind::Program, s, records),
                (Some("port"), Some(s)) if records.is_empty() => init(&a.dir.join(name), name, s),
                (Some("port"), _) => Err(usage("a port needs a signature; its records go in blood-anything.json".into())),
                _ => Err(usage("new needs --kind library, --kind program or --kind port".into())),
            }
        }
        "lock" => {
            let p = load()?;
            if p.kind == Kind::Port { Err(usage("a port has a recording: use `record`".into())) } else { newcode::lock(&p) }
        }
        "record" | "link" | "bench" if load()?.kind != Kind::Port => Err(usage(format!("`{}` is for ports; new code has no original", a.command))),
        "build" | "gate" if (flag("--windows").is_some() || flag("--bundle").is_some()) && load()?.kind != Kind::Port => Err(usage("bundles are for ports so far".into())),
        "record" => checks::record(&load()?),
        "build" => checks::build_command(&load()?, flag("--windows").map(Path::new)),
        "link" => checks::link_command(&load()?, Path::new(flag("--bundle").ok_or_else(|| usage("link needs --bundle DIR".into()))?)),
        "diff" => {
            let p = load()?;
            if p.kind == Kind::Port { checks::diff(&p) } else { newcode::diff(&p) }
        }
        "fuzz" => {
            let p = load()?;
            let (count, seed) = (number("--count")?.map_or(p.held_out, |n| n as usize), number("--seed")?.unwrap_or_else(random_seed));
            if p.kind == Kind::Port { checks::fuzz(&p, count, seed) } else { newcode::fuzz(&p, count, seed) }
        }
        "bench" => checks::bench(&load()?),
        "gate" => {
            let p = load()?;
            if p.kind == Kind::Port { checks::gate(&p, flag("--bundle").map(Path::new), number("--seed")?) } else { newcode::gate(&p, number("--seed")?) }
        }
        "selftest" => selftest::run(flag("--only"), flag("--keep").is_some()),
        other => Err(usage(format!("unknown command `{other}`; try `blood-anything help`"))),
    }
}

/// The command that fits what just happened. Commands that know better have set it already.
fn follow_up(a: &Asked, r: &mut Report) {
    let same = |extra: &str| {
        let mut words = a.command.clone();
        for (k, v) in a.flags.iter().filter(|f| f.0 != "--seed") {
            words += &if v.is_empty() { format!(" {k}") } else { format!(" {k} {v}") };
        }
        Some(command_line(&a.dir, &(words + extra)))
    };
    let failed = |name: &str| r.checks.iter().any(|c| c.name == name && c.state == report::State::Fail);
    r.next = match (a.command.as_str(), r.exit) {
        ("next" | "init" | "new" | "selftest" | "guide", _) => return,
        ("gate", 0) if a.flags.iter().any(|f| f.0 == "--seed") => same(""),
        ("gate", 0) => None,
        ("gate", _) if failed("recording") => Some(command_line(&a.dir, "record")),
        ("gate", _) if a.flags.iter().any(|f| f.0 == "--bundle") => {
            let dir = a.flags.iter().find(|f| f.0 == "--bundle").map_or("DIR", |f| f.1.as_str());
            r.todo = r.todo.take().map(|t| format!("{t}; then, where Blood is, run `{}`", command_line(&a.dir, &format!("build --windows {dir}"))));
            same("")
        }
        // The same fresh inputs again, so that a fix can be seen to work.
        ("gate", _) if failed("held-out") || failed("fresh") || failed("rules") => same(&format!(" --seed {}", r.data["seed"])),
        ("gate" | "build" | "doctor", e) if e > 0 => same(""),
        ("link", 0) => a.flags.first().map(|f| command_line(&a.dir, &format!("gate --bundle {}", f.1))),
        ("link", _) => same(""),
        ("doctor" | "record" | "lock", _) => {
            let step = checks::next_step(&a.dir);
            r.todo = r.todo.take().or(step.1);
            step.2
        }
        _ => Some(command_line(&a.dir, "gate")),
    };
}

fn main() -> ExitCode {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|a| a == "__host") {
        return match host::serve(&args[1..]) {
            Ok(()) => ExitCode::SUCCESS,
            Err(Stop::Failed(e) | Stop::Usage(e) | Stop::NoCompiler(e)) => {
                eprintln!("{e}");
                ExitCode::FAILURE
            }
        };
    }
    let as_json = args.iter().any(|a| a == "--json");
    args.retain(|a| a != "--json");
    if args.first().is_none_or(|a| matches!(a.as_str(), "help" | "--help" | "-h")) {
        println!("{HELP}");
        return ExitCode::SUCCESS;
    }
    let asked = parse(&args);
    let done = asked.as_ref().map_err(|e| match e {
        Stop::Usage(s) | Stop::Failed(s) | Stop::NoCompiler(s) => usage(s.clone()),
    }).and_then(run);
    let mut r = done.unwrap_or_else(|stop| {
        let (verdict, exit, text) = match stop {
            Stop::Failed(s) => ("fail", 1, s),
            Stop::Usage(s) => ("error", 2, s),
            Stop::NoCompiler(s) => ("no_compiler", 3, s),
        };
        Report { verdict, exit, ..Report::new().say(text) }
    });
    if let Ok(a) = &asked {
        r.command = a.command.clone();
        if r.checks.is_empty() && r.exit > 0 {
            // It stopped before any check: what is missing decides what comes next.
            r.next = match r.exit {
                1 => {
                    let step = checks::next_step(&a.dir);
                    r.todo = step.1;
                    step.2
                }
                2 => Some("blood-anything help".into()),
                _ => Some(command_line(&a.dir, "doctor")),
            };
        } else {
            follow_up(a, &mut r);
        }
        if !matches!(a.command.as_str(), "next" | "doctor" | "init" | "new" | "selftest" | "guide")
            && let Ok(p) = Project::load(&a.dir)
        {
            r.save(&p);
        }
    }
    r.show(as_json);
    ExitCode::from(r.exit)
}
