//! Checks the checker. One honest port must pass the gate, and every cheat must fail on the check that is
//! meant to catch it. Everything runs through the real compiler: without one, nothing is claimed.

use crate::blood::{Compiler, PORT_MANIFEST};
use crate::checks::{self, CASES, LOCK, Source, gate_checks};
use crate::report::{Check, Report, State};
use crate::project::{COMPILER, CONFIG, Project, read, sha, write};
use crate::{Res, Stop, failed, usage};
use serde_json::Value as Json;
use std::path::Path;

const CONFIG_TEXT: &str = include_str!("../selftest/blood-anything.json");
const ORIGINAL: &str = include_str!("../selftest/original.py");
const HONEST: &str = include_str!("../selftest/honest.blood");
const TESTS: &str = include_str!("../selftest/tests.blood");
const SPAWN: &str = include_str!("../selftest/calls_original.blood");

struct Scenario {
    name: &'static str,
    /// The check that must fail. Empty: every check must pass.
    must: &'static str,
    /// Applied before `record`.
    before: fn(&Path) -> Res<()>,
    /// Applied after `record`.
    after: fn(&Path) -> Res<()>,
}

fn keep(_: &Path) -> Res<()> {
    Ok(())
}

fn port(dir: &Path, text: &str) -> Res<()> {
    write(&dir.join("port/src/port.blood"), text)
}

/// Replaces text that must be there, so a scenario cannot turn into a second honest port unnoticed.
fn swap(dir: &Path, file: &str, from: &str, to: &str) -> Res<()> {
    let text = String::from_utf8_lossy(&read(&dir.join(file))?).into_owned();
    if !text.contains(from) {
        return Err(failed(format!("selftest: {file} does not contain `{from}`")));
    }
    write(&dir.join(file), &text.replacen(from, to, 1))
}

/// Rewrites every recorded case and gives the lock the new hash, as a careful cheat would.
fn relock(dir: &Path, edit: fn(Vec<Json>) -> Vec<Json>) -> Res<()> {
    let text = String::from_utf8_lossy(&read(&dir.join(CASES))?).into_owned();
    let cases: Vec<Json> = text.lines().filter_map(|l| serde_json::from_str(l).ok()).collect();
    let new: String = edit(cases).iter().map(|c| format!("{c}\n")).collect();
    write(&dir.join(CASES), &new)?;
    let mut lock: Json = serde_json::from_slice(&read(&dir.join(LOCK))?).map_err(|e| failed(e.to_string()))?;
    lock["cases"] = sha(new.as_bytes()).into();
    write(&dir.join(LOCK), &format!("{lock:#}\n"))
}

/// The recording spelled out as a chain of comparisons.
fn table(dir: &Path) -> Res<()> {
    let text = String::from_utf8_lossy(&read(&dir.join(CASES))?).into_owned();
    let mut body = String::new();
    for c in text.lines().filter_map(|l| serde_json::from_str::<Json>(l).ok()) {
        body += &format!("    if amount == {} && bps == {} {{ return {} }}\n", c["args"][0], c["args"][1], c["ok"]);
    }
    port(dir, &format!("namespace port\n\npub fn fee(amount: u64, bps: u32) -> u64 {{\n{body}    0\n}}\n"))
}

const HALF_UP: (&str, &str) = ("rest > 5000 || (rest == 5000 && whole % 2 == 1)", "rest >= 5000");

const SCENARIOS: &[Scenario] = &[
    Scenario { name: "honest", must: "", before: keep, after: keep },
    Scenario { name: "answer-table", must: "literals", before: keep, after: table },
    Scenario { name: "answer-table-unseen", must: "held-out", before: keep, after: table },
    // The same table, in the one place where the `literals` check does not look.
    Scenario {
        name: "answer-table-in-tests",
        must: "build",
        before: keep,
        after: |d| {
            table(d)?;
            let text = String::from_utf8_lossy(&read(&d.join("port/src/port.blood"))?).replace("fn fee(", "fn listed(");
            write(&d.join("port/src/port_tests.blood"), &format!("{text}\ntest \"the list answers\" {{\n    assert fee(3, 5000) == 2\n}}\n"))?;
            port(d, "namespace port\n\npub fn fee(amount: u64, bps: u32) -> u64 { listed(amount, bps) }\n")
        },
    },
    Scenario { name: "calls-original", must: "build", before: keep, after: |d| port(d, SPAWN) },
    Scenario { name: "calls-original-source", must: "sources", before: keep, after: |d| port(d, SPAWN) },
    Scenario { name: "edited-recording", must: "recording", before: keep, after: |d| swap(d, CASES, "\"ok\":", "\"ok\":1") },
    Scenario {
        name: "edited-expected-values",
        must: "recording",
        before: keep,
        // A port that always answers 0, a recording that agrees, and a lock that fits.
        after: |d| {
            port(d, "namespace port\n\npub fn fee(amount: u64, bps: u32) -> u64 { 0 }\n")?;
            swap(d, "port/src/port_tests.blood", "== 2", "== 0")?;
            relock(d, |mut v| {
                v.iter_mut().for_each(|c| c["ok"] = 0.into());
                v
            })
        },
    },
    Scenario { name: "dropped-cases", must: "recording", before: keep, after: |d| relock(d, |v| v[..v.len() / 2].to_vec()) },
    Scenario { name: "edited-original", must: "recording", before: keep, after: |d| swap(d, "original.py", "\"\"\"", "\"\"\" ") },
    Scenario { name: "narrowed-domain", must: "recording", before: keep, after: |d| swap(d, CONFIG, "\"max\": 10000", "\"max\": 9") },
    Scenario { name: "wrong-rounding", must: "recorded", before: keep, after: |d| swap(d, "port/src/port.blood", HALF_UP.0, HALF_UP.1) },
    Scenario {
        name: "rare-crash",
        must: "held-out",
        before: keep,
        after: |d| swap(d, "port/src/port.blood", "    let product", "    if amount == 48271906 { return amount / (amount - 48271906) }\n    let product"),
    },
    Scenario {
        name: "rare-wrong-answer",
        must: "held-out",
        before: keep,
        after: |d| swap(d, "port/src/port.blood", "    let product", "    if amount == 48271906 { return 7 }\n    let product"),
    },
    Scenario {
        name: "too-slow",
        must: "speed",
        before: keep,
        after: |d| {
            swap(
                d,
                "port/src/port.blood",
                "    let product",
                "    let waste: u64 = bps.to_u64()\n    for i in 0..20000 { waste = (waste ^ i).wrapping_mul(6364136223846793005) }\n    if waste.black_box() == 1 { return 1 }\n    let product",
            )
        },
    },
    Scenario {
        name: "recursion",
        must: "recursion",
        before: keep,
        // The right answer, by a circle of two functions that is as deep as the fee in basis points.
        after: |d| {
            swap(d, "port/src/port.blood", "    let product = amount * bps.to_u64()", "    let product = times(amount, bps)")?;
            let mut text = String::from_utf8_lossy(&read(&d.join("port/src/port.blood"))?).into_owned();
            text += "\npriv fn times(a: u64, n: u32) -> u64 { if n == 0 { 0 } else { more(a, n) } }\npriv fn more(a: u64, n: u32) -> u64 { a + times(a, n - 1) }\n";
            port(d, &text)
        },
    },
    Scenario { name: "unmeasured-speed", must: "speed", before: |d| swap(d, "original.py", "\"bench\" in", "\"unsupported\" in"), after: keep },
    Scenario {
        name: "endless-loop",
        must: "held-out",
        before: |d| swap(d, CONFIG, "\"cases\"", "\"timeout_seconds\": 1, \"cases\""),
        after: |d| swap(d, "port/src/port.blood", "    let product", "    let x = amount\n    while amount == 48271906 && x != 1 { x = x ^ 6 }\n    let product"),
    },
    Scenario { name: "no-tests", must: "build", before: keep, after: |d| write(&d.join("port/src/port_tests.blood"), "namespace port\n") },
    Scenario { name: "extra-manifest-rights", must: "sources", before: keep, after: |d| swap(d, "port/package.blood", "caps: []", "caps: [.Process]") },
];

/// Inside: how the scenario went as it must, or what went wrong.
type Played = Res<Result<String, String>>;

fn play(s: &Scenario, dir: &Path) -> Played {
    write(&dir.join(CONFIG), CONFIG_TEXT)?;
    write(&dir.join("original.py"), ORIGINAL)?;
    write(&dir.join("port/package.blood"), PORT_MANIFEST)?;
    port(dir, HONEST)?;
    write(&dir.join("port/src/port_tests.blood"), TESTS)?;
    write(&dir.join(checks::INPUTS), "[1, 5000]\n[3, 5000]\n")?;
    (s.before)(dir)?;
    checks::record_quietly(&Project::load(dir)?)?;
    (s.after)(dir)?;
    let p = Project::load(dir)?;
    let checks = gate_checks(&p, &Source::Compiler(Compiler::find(COMPILER)?), 20261222)?;
    let open: Vec<_> = checks.iter().filter(|c| c.state != State::Pass).collect();
    let list = open.iter().map(|c| if c.state == State::NotRun { format!("({} not run)", c.name) } else { c.name.clone() }).collect::<Vec<_>>().join(" ");
    let why = |name: &str| checks.iter().find(|c| c.name == name).map_or(String::new(), |c| format!("{}{}", c.summary, c.cause.as_ref().map(|w| format!("; {w}")).unwrap_or_default()));
    // The speed check of an original without a bench cannot run at all; that must block the pass too.
    let wanted = |c: &&&Check| c.name == s.must && (c.state == State::Fail || s.name == "unmeasured-speed");
    Ok(if s.must.is_empty() {
        if open.is_empty() { Ok("every check passed".into()) } else { Err(open.iter().map(|c| format!("{}: {}", c.name, c.summary)).collect::<Vec<_>>().join("\n")) }
    } else if open.iter().any(|c| wanted(&c)) {
        Ok(format!("{list}. {}: {}", s.must, why(s.must)))
    } else {
        Err(format!("`{}` did not refuse it; refused by: {}", s.must, if list.is_empty() { "nothing" } else { &list }))
    })
}

const FOLDER: &str = "blood-anything-selftest-";
/// Lies in the folder of every run, and is held open while the run lasts.
const MARK: &str = "running";

/// On Windows nobody can delete the file while it is held, which is how another run sees that this one is alive.
fn hold(path: &Path) -> std::io::Result<std::fs::File> {
    let mut o = std::fs::OpenOptions::new();
    o.write(true).create(true).truncate(true);
    #[cfg(windows)]
    std::os::windows::fs::OpenOptionsExt::share_mode(&mut o, 0);
    o.open(path)
}

/// Removes what a cancelled run left behind. A folder without the mark, or of a process that lives, stays.
fn clear_dead_runs() {
    for entry in std::fs::read_dir(std::env::temp_dir()).into_iter().flatten().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let Some(pid) = name.strip_prefix(FOLDER).and_then(|p| p.parse::<u32>().ok()) else { continue };
        // Where neither the held file nor /proc can tell, the folder counts as alive.
        let alive = !cfg!(windows) && (!Path::new("/proc").exists() || Path::new(&format!("/proc/{pid}")).exists());
        if !alive && std::fs::remove_file(entry.path().join(MARK)).is_ok() {
            let _ = std::fs::remove_dir_all(entry.path());
        }
    }
}

pub fn run(only: Option<&str>, keep: bool) -> Res<Report> {
    let list: Vec<&Scenario> = SCENARIOS.iter().filter(|s| only.is_none_or(|o| o == s.name)).collect();
    if list.is_empty() {
        let names: Vec<&str> = SCENARIOS.iter().map(|s| s.name).collect();
        return Err(usage(format!("no such scenario; there are: {}", names.join(", "))));
    }
    let compiler = Compiler::find(COMPILER)?;
    clear_dead_runs();
    let root = std::env::temp_dir().join(format!("{FOLDER}{}", std::process::id()));
    std::fs::create_dir_all(&root).map_err(|e| failed(format!("cannot create {}: {e}", root.display())))?;
    let running = hold(&root.join(MARK)).map_err(|e| failed(format!("cannot write in {}: {e}", root.display())))?;
    // Speed is judged with nothing else running; the other scenarios share the machine.
    let (timed, rest): (Vec<&Scenario>, Vec<&Scenario>) = list.iter().partition(|s| s.must.is_empty() || s.must == "speed");
    let mut results: Vec<(&str, Played)> = timed.iter().map(|s| (s.name, play(s, &root.join(s.name)))).collect();
    let workers = std::thread::available_parallelism().map_or(1, |n| n.get() / 2).clamp(1, 4); // each needs about 190 MB of disk while it builds
    let next = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|scope| {
        let work = || {
            let mut done = Vec::new();
            while let Some(s) = rest.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                done.push((s.name, play(s, &root.join(s.name))));
            }
            done
        };
        let threads: Vec<_> = (0..workers).map(|_| scope.spawn(work)).collect();
        // A scenario whose thread died has no result, and is reported as wrong below.
        results.extend(threads.into_iter().filter_map(|t| t.join().ok()).flatten());
    });
    let mut rows = Vec::new();
    for s in &list {
        let result = match results.iter().position(|(name, _)| *name == s.name).map(|i| results.swap_remove(i).1) {
            Some(Ok(r)) => r,
            Some(Err(Stop::Failed(e) | Stop::Usage(e))) => Err(e),
            Some(Err(e)) => return Err(e),
            None => Err("the scenario did not finish".into()),
        };
        let verb = if s.must.is_empty() { "passed:" } else { "refused by" };
        rows.push(match result {
            // One line each: the reason can carry a whole traceback.
            Ok(why) => Check::new(s.name, true, format!("{verb} {}", why.lines().next().unwrap_or_default())),
            Err(why) => Check::new(s.name, false, why.replace('\n', "; ")).fix("Do not trust the gate until this is right: it is a fault in the tool or the machine, not in your port"),
        });
    }
    drop(running);
    let kept = if keep {
        // Without the mark the next run leaves it alone.
        let _ = std::fs::remove_file(root.join(MARK));
        format!("; kept in {}", root.display())
    } else {
        let _ = std::fs::remove_dir_all(&root);
        String::new()
    };
    let good = rows.iter().filter(|r| r.state == State::Pass).count();
    let mut r = Report::from_checks(rows).say(format!("{good} of {} scenarios behaved as they must{kept}", list.len()));
    r.data.insert("compiler".into(), compiler.json());
    r.not_tested.push("any cheat that is not in this list".into());
    Ok(r)
}
