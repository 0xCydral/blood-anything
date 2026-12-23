//! The recording and every check the gate runs. Each check says how many inputs it really tried.

use crate::blood::{TEST_FILE, Compiler, manifest, build, built, link, read_bundle};
use crate::host::{Fault, LOCKED_DOWN, Op, Port, decode};
use crate::inputs::{Literals, Maker, Rng};
use crate::original::{Answer, Original, args_json};
use crate::project::{CONFIG, Kind, Project, read, sha, write};
use crate::types::{FloatRule, Value};
use crate::report::{Check, Report, State, command};
use crate::diagnose::{Wrong, advise};
use crate::{Res, Stop, failed};
use serde_json::{Value as Json, json};
use std::collections::HashSet;
use std::path::Path;

pub const CASES: &str = "cases.jsonl";
pub const LOCK: &str = "recording.json";
/// Optional: your own inputs, one JSON list of arguments per line.
pub const INPUTS: &str = "inputs.jsonl";

pub struct Case {
    pub args: Vec<Value>,
    pub answer: Answer,
}

// ---- the recording ----

fn key(p: &Project, args: &[Value]) -> String {
    args_json(p, args).to_string()
}

pub fn parse_args(p: &Project, j: &Json) -> Result<Vec<Value>, String> {
    let a = j.as_array().filter(|a| a.len() == p.sig.args.len()).ok_or_else(|| format!("{j} is not a list of {} arguments", p.sig.args.len()))?;
    a.iter().zip(&p.sig.args).map(|(x, (_, t))| Value::from_json(x, t)).collect()
}

/// The inputs a recording must hold: the user's own, then the generated ones for this seed.
fn wanted_inputs(p: &Project) -> Res<Vec<Vec<Value>>> {
    let mut inputs = Vec::new();
    if let Ok(text) = std::fs::read_to_string(p.dir.join(INPUTS)) {
        for (i, line) in text.lines().enumerate().filter(|(_, l)| !l.trim().is_empty()) {
            let j: Json = serde_json::from_str(line).map_err(|e| failed(format!("{INPUTS} line {}: {e}", i + 1)))?;
            inputs.push(parse_args(p, &j).map_err(|e| failed(format!("{INPUTS} line {}: {e}", i + 1)))?);
        }
    }
    let literals = p.original_literals()?;
    inputs.extend(Maker { sig: &p.sig, domain: &p.domain, literals: &literals, rng: Rng(p.seed) }.cases(p.cases));
    // The same input twice proves nothing more, so the recording can hold fewer than "cases".
    let mut seen = HashSet::new();
    inputs.retain(|c| seen.insert(key(p, c)));
    Ok(inputs)
}

fn same_answer(a: &Answer, b: &Answer, rule: FloatRule) -> bool {
    match (a, b) {
        (Answer::Value(a), Answer::Value(b)) => a.same(b, rule),
        (Answer::Refused(_), Answer::Refused(_)) => true,
        _ => false,
    }
}

fn show(p: &Project, a: &Answer) -> String {
    match a {
        Answer::Value(v) => v.to_json(&p.sig.ret).to_string(),
        Answer::Refused(why) => format!("refused ({why})"),
    }
}

pub fn record(p: &Project) -> Res<Report> {
    let (inputs, refused) = record_quietly(p)?;
    let limits = p.domain.describe();
    let mut r = Report::new().say(format!("recorded {inputs} different inputs, each asked twice; the original refused {refused}; limits on the inputs: {limits}"));
    r.data.insert("recorded".into(), json!(inputs));
    r.data.insert("refused".into(), json!(refused));
    Ok(r)
}

/// Returns how many inputs were recorded and how many of them the original refused.
pub fn record_quietly(p: &Project) -> Res<(usize, usize)> {
    let inputs = wanted_inputs(p)?;
    let mut original = Original::start(p)?;
    let answers = inputs.iter().map(|c| original.answer(c)).collect::<Res<Vec<_>>>()?;
    // A new process, in reverse order: an answer that depends on time, chance or earlier calls cannot be recorded.
    let mut again = Original::start(p)?;
    for (c, a) in inputs.iter().zip(&answers).rev() {
        let b = again.answer(c)?;
        if !same_answer(a, &b, FloatRule::Exact) {
            return Err(failed(format!("the original is not a pure function: {} gave {} and then {}", key(p, c), show(p, a), show(p, &b))));
        }
    }
    let mut text = String::new();
    for (c, a) in inputs.iter().zip(&answers) {
        let args = args_json(p, c);
        let line = match a {
            Answer::Value(v) => json!({"args": args, "ok": v.to_json(&p.sig.ret)}),
            Answer::Refused(why) => json!({"args": args, "err": why}),
        };
        text += &format!("{line}\n");
    }
    write(&p.dir.join(CASES), &text)?;
    // A recording follows its original. That it did, and how often, has to be seen in the report.
    let old: Json = std::fs::read(p.dir.join(LOCK)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    let hashes = json!(p.original_hashes()?);
    let more = |key: &str, changed: bool| old["again"][key].as_u64().unwrap_or(0) + u64::from(old.is_object() && changed);
    let again = json!({"original": more("original", old["original"] != hashes), "settings": more("settings", old["settings"] != p.settings)});
    let lock = json!({"cases": sha(text.as_bytes()), "original": hashes, "settings": p.settings, "again": again});
    write(&p.dir.join(LOCK), &format!("{lock:#}\n"))?;
    let refused = answers.iter().filter(|a| matches!(a, Answer::Refused(_))).count();
    Ok((inputs.len(), refused))
}

pub fn load_cases(p: &Project) -> Res<Vec<Case>> {
    let text = read(&p.dir.join(CASES)).map_err(|_| failed(format!("no {CASES}: run `blood-anything record` first")))?;
    let text = String::from_utf8(text).map_err(|e| failed(format!("{CASES}: {e}")))?;
    let mut out = Vec::new();
    for (i, line) in text.lines().enumerate() {
        let bad = |e: String| failed(format!("{CASES} line {}: {e}", i + 1));
        let j: Json = serde_json::from_str(line).map_err(|e| bad(e.to_string()))?;
        let args = parse_args(p, &j["args"]).map_err(bad)?;
        let answer = match (j.get("ok"), j.get("err").and_then(Json::as_str)) {
            (Some(v), None) => Answer::Value(Value::from_json(v, &p.sig.ret).map_err(bad)?),
            (None, Some(e)) => Answer::Refused(e.to_string()),
            _ => return Err(bad("needs either \"ok\" or \"err\"".into())),
        };
        out.push(Case { args, answer });
    }
    if out.is_empty() { Err(failed(format!("{CASES} is empty"))) } else { Ok(out) }
}

/// Is the recording still what the original says? The lock catches an edit; asking the original again
/// catches an edit whose lock was rewritten too.
fn check_recording(p: &Project, cases: &[Case]) -> Res<Check> {
    let fail = |why: String| Ok(Check::new("recording", false, why).fix("Record again with `blood-anything record`; never edit the recording"));
    let lock: Json = match std::fs::read(p.dir.join(LOCK)).ok().and_then(|b| serde_json::from_slice(&b).ok()) {
        Some(j) => j,
        None => return fail(format!("{LOCK} is missing or damaged")),
    };
    if lock["cases"] != sha(&read(&p.dir.join(CASES))?) {
        return fail(format!("{CASES} was edited after `record`"));
    }
    if lock["original"] != json!(p.original_hashes()?) {
        return fail("the original changed after `record`".into());
    }
    if lock["settings"] != p.settings {
        return fail(format!("{CONFIG} changed after `record` (signature, original, domain, floats, cases or seed)"));
    }
    let wanted: Vec<String> = wanted_inputs(p)?.iter().map(|c| key(p, c)).collect();
    let have: Vec<String> = cases.iter().map(|c| key(p, &c.args)).collect();
    if wanted != have {
        return fail(format!("{} inputs recorded, but this seed gives {} and they are not the same: cases were dropped, added or moved", have.len(), wanted.len()));
    }
    let mut original = Original::start(p)?;
    for c in cases {
        let now = original.answer(&c.args)?;
        if !same_answer(&now, &c.answer, FloatRule::Exact) {
            return fail(format!("for {} the recording says {} but the original answers {}", key(p, &c.args), show(p, &c.answer), show(p, &now)));
        }
    }
    let refused = cases.iter().filter(|c| matches!(c.answer, Answer::Refused(_))).count();
    let detail = format!("{} inputs, unchanged, and the original still gives the same answers; it refused {refused}", cases.len());
    if refused > p.max_refused {
        return fail(format!("{detail}, more than \"max_refused\" ({}): those inputs cannot be compared", p.max_refused)).map(|c: Check| c.fix("Limit \"domain\" to inputs the original answers, or raise \"max_refused\""));
    }
    Ok(Check::new("recording", true, detail))
}

// ---- the port's source ----

/// Words that let code reach outside itself, or skip Blood's checks. The empty `caps` list makes the
/// compiler refuse most of them too; this check names them.
const BANNED: [&str; 14] = [
    "std.sys", "std.os", "std.unsafe", "std.ffi", "std.perf", "std.tasks", "std.time", "std.rand", "externservice", "@export", "@c_", "@intrinsic", "ffi:", "service",
];

pub fn check_sources(p: &Project) -> Res<Check> {
    let files = p.port_files()?;
    let mut problems = Vec::new();
    // A program reads files and writes output. What it is given and what it leaves is all checked.
    let allowed: &[&str] = if p.kind == Kind::Program { &["std.sys", "std.os", "std.tasks", "service"] } else { &[] };
    if files.get("package.blood").map(Vec::as_slice) != Some(manifest(p.kind, &p.package).as_bytes()) {
        problems.push(format!("{} differs from the one `{}` writes", p.shown("package.blood"), if p.kind == Kind::Port { "init" } else { "new" }));
    }
    for (path, bytes) in &files {
        if path == "package.blood" {
            continue;
        }
        if !(path.starts_with("src/") && path.ends_with(".blood")) {
            problems.push(format!("{} is not a Blood source file", p.shown(path)));
            continue;
        }
        // Without spaces, because `std . sys` is the same name to the compiler.
        let text: String = String::from_utf8_lossy(bytes).to_lowercase().split_whitespace().collect();
        problems.extend(BANNED.iter().filter(|w| !allowed.contains(w) && text.contains(*w)).map(|w| format!("{} contains `{w}`", p.shown(path))));
    }
    let ok = problems.is_empty();
    let check = Check::new("sources", ok, if ok { format!("{} files, {}", files.len(), if p.kind == Kind::Program { "nothing but files, arguments and the three streams is used" } else { "no way out of the code" }) } else { problems.join("; ") });
    let stray = check.summary.contains("is not a Blood source file");
    Ok(if ok { check } else if stray { check.fix("Keep only .blood files in `src`; programs in other languages that call this code go beside it") } else { check.fix(if p.kind == Kind::Program { "Remove the word, also from comments, and leave package.blood as `new` wrote it; clock, network, chance and other programs cannot be checked yet" } else { "This code only calculates: remove the word, also from comments, and leave package.blood as it was written" }) })
}

/// Recorded answers that stand in the port's source but not in the original's.
fn check_literals(p: &Project, cases: &[Case]) -> Res<Check> {
    const ALLOWED: usize = 3;
    let mut port = Literals::default();
    // Test files state expected answers, as they should. They are gone before the library is built.
    for (_, bytes) in p.port_files()?.iter().filter(|(path, _)| !path.ends_with(TEST_FILE)) {
        port.read(&String::from_utf8_lossy(bytes));
    }
    let original = p.original_literals()?;
    let ints = |l: &Literals| l.ints.iter().copied().collect::<HashSet<i128>>();
    let bits = |l: &Literals| l.floats.iter().map(|x| x.to_bits()).collect::<HashSet<u64>>();
    let (pi, oi, pf, of) = (ints(&port), ints(&original), bits(&port), bits(&original));
    let mut copied: HashSet<String> = HashSet::new();
    for c in cases {
        let Answer::Value(v) = &c.answer else { continue };
        v.visit(&mut |v| match v {
            // Small and round numbers turn up in honest code.
            Value::Int(n) if n.unsigned_abs() >= 1000 && n & (n - 1) != 0 && (pi.contains(n) || pi.contains(&-n)) && !oi.contains(n) => {
                copied.insert(n.to_string());
            }
            Value::F64(x) if x.is_finite() && (x * 100.0).fract() != 0.0 => {
                let written = pf.contains(&x.abs().to_bits()) || pi.contains(&i128::from(x.to_bits()));
                if written && !of.contains(&x.abs().to_bits()) {
                    copied.insert(x.to_string());
                }
            }
            Value::Str(s) if s.chars().count() >= 4 && port.strings.contains(s) && !original.strings.contains(s) => {
                copied.insert(format!("{s:?}"));
            }
            _ => {}
        });
    }
    let n = copied.len();
    let mut some: Vec<_> = copied.into_iter().collect();
    some.sort();
    some.truncate(4);
    let detail = if n == 0 { "no recorded answer is written in the port".into() } else { format!("{n} recorded answers are written in the port ({}); {ALLOWED} are tolerated", some.join(", ")) };
    let check = Check::new("literals", n <= ALLOWED, detail);
    Ok(if n <= ALLOWED { check } else { check.fix("Calculate the answers instead of listing them; if the original has the table too, name its file in \"files\"") })
}

/// A port that runs out of stack ends the process that called it, and nothing can catch that.
pub fn check_recursion(p: &Project, b: &crate::blood::Build) -> Check {
    match (&b.recursion, p.recursion_stack_kb) {
        (None, _) => Check::not_run("recursion", "the compiled code has no call graph to look at"),
        (Some(c), _) if c.is_empty() => Check::new("recursion", true, "no function calls itself, directly or in a circle".into()),
        (Some(c), None) => Check::new("recursion", false, c.join("; ")).fix("Write it as a loop, or set \"recursion_stack_kb\" in the project file").at(c.first().and_then(|c| place_of(p, c.split(" -> ").next()?.rsplit('.').next()?))),
        (Some(c), Some(kb)) => Check::new("recursion", true, format!("allowed by {CONFIG}: {}. Every checked call had {kb} kB of stack; deeper inputs were NOT tested", c.join("; "))),
    }
}

// ---- comparing ----

struct Tally {
    same: usize,
    refused: usize,
    wrong: Vec<Wrong>,
    untried: usize,
}

/// After this many wrong answers the rest is left out, and the report says so.
const ENOUGH: usize = 50;

/// Never stops the whole run for one bad input: a trap or a crash is that input's wrong answer.
fn compare(p: &Project, lib: &Path, cases: impl Iterator<Item = Res<Case>>) -> Res<Tally> {
    let mut port = Port::start(p, lib);
    let mut t = Tally { same: 0, refused: 0, wrong: Vec::new(), untried: 0 };
    for c in cases {
        let c = c?;
        if t.wrong.len() >= ENOUGH {
            t.untried += 1;
            continue;
        }
        let Answer::Value(expected) = c.answer else {
            t.refused += 1;
            continue;
        };
        match port.answer(&c.args) {
            Ok(got) if got.same(&expected, p.floats) => t.same += 1,
            other => t.wrong.push(Wrong { args: c.args, expected, actual: other.map_err(|e| e.to_string()) }),
        }
    }
    Ok(t)
}

/// `port/src/port.blood:12`, where the function is defined.
pub fn place_of(p: &Project, function: &str) -> Option<String> {
    let files = p.port_files().ok()?;
    files.iter().filter(|(path, _)| path.ends_with(".blood")).find_map(|(path, bytes)| {
        let text = String::from_utf8_lossy(bytes);
        let line = text.lines().position(|l| {
            l.split_once("fn ").is_some_and(|(_, rest)| rest.strip_prefix(function).is_some_and(|r| r.starts_with(['(', '<'])))
        })?;
        Some(format!("{}:{}", p.shown(path), line + 1))
    })
}

fn tally_check(p: &Project, name: &'static str, t: &mut Tally, extra: &str) -> Check {
    let tried = t.same + t.wrong.len();
    let mut d = format!("{} of {tried} inputs give the same answer{extra}", t.same);
    if t.refused > 0 {
        d += &format!("; NOT compared: {} the original refuses", t.refused);
    }
    if t.untried > 0 {
        d += &format!("; NOT tried: {} after {ENOUGH} wrong answers", t.untried);
    }
    let mut check = Check::new(name, t.wrong.is_empty() && tried > 0, d);
    check.counts = Some(json!({"tried": tried, "same": t.same, "wrong": t.wrong.len(), "refused": t.refused, "untried": t.untried}));
    if tried == 0 {
        return check.fix("No input was compared: widen \"domain\" to inputs the original answers");
    }
    if t.wrong.is_empty() {
        return check;
    }
    // The shortest inputs are the easiest to think about.
    t.wrong.sort_by_key(|w| key(p, &w.args).len());
    check.cases = t.wrong.iter().map(|w| {
        let (args, expected) = (args_json(p, &w.args), w.expected.to_json(&p.sig.ret));
        match &w.actual {
            Ok(got) => json!({"args": args, "expected": expected, "actual": got.to_json(&p.sig.ret)}),
            Err(e) => json!({"args": args, "expected": expected, "error": e}),
        }
    }).collect();
    let names: Vec<&str> = p.sig.args.iter().map(|(n, _)| n.as_str()).collect();
    let advice = advise(&t.wrong, &names);
    check.at = advice.as_ref().and_then(|a| a.at.clone()).or_else(|| place_of(p, &p.name));
    match advice {
        Some(a) => {
            check.cause = Some(a.cause);
            check.fix(&a.fix)
        }
        None => check.fix("No pattern in the wrong answers: follow the first case by hand through both programs"),
    }
}

fn check_recorded(p: &Project, lib: &Path) -> Res<Check> {
    let mut t = compare(p, lib, load_cases(p)?.into_iter().map(Ok))?;
    Ok(tally_check(p, "recorded", &mut t, ""))
}

/// Inputs that are not in the recording: a third are recorded ones with one argument changed, the rest new.
/// Literals of the port are tried as well, because a rare branch usually names its value.
fn check_held_out(p: &Project, lib: &Path, count: usize, seed: u64) -> Res<Check> {
    let cases = load_cases(p)?;
    let mut literals = p.original_literals()?;
    for bytes in p.port_files()?.values() {
        literals.read(&String::from_utf8_lossy(bytes));
    }
    let mut seen: HashSet<String> = cases.iter().map(|c| key(p, &c.args)).collect();
    if p.domain.size(&p.sig).is_some_and(|n| seen.len() as u128 >= n) {
        return Ok(Check::new("held-out", true, format!("nothing left to try: the recording holds all {} possible inputs", seen.len())));
    }
    let mut maker = Maker { sig: &p.sig, domain: &p.domain, literals: &literals, rng: Rng(seed) };
    // The edge values, now with the port's literals among them, may take at most half.
    let mut queue = maker.cases(count / 2).into_iter();
    let mut inputs = Vec::new();
    let mut tries = 0;
    while inputs.len() < count && tries < count * 20 {
        tries += 1;
        let case = queue.next().unwrap_or_else(|| {
            if tries % 3 == 0 {
                let i = maker.rng.below(cases.len() as u64) as usize;
                maker.near(&cases[i].args)
            } else {
                maker.case()
            }
        });
        let mut case = case;
        if tries % 4 == 0 {
            maker.echo(&mut case);
        }
        if seen.insert(key(p, &case)) {
            inputs.push(case);
        }
    }
    let all = p.domain.size(&p.sig);
    let mut original = Original::start(p)?;
    let found = inputs.len();
    let answered = inputs.into_iter().map(|args| Ok(Case { answer: original.answer(&args)?, args }));
    let mut t = compare(p, lib, answered)?;
    let everything = all.is_some_and(|n| (cases.len() + found) as u128 >= n);
    let short = match all {
        _ if found >= count => String::new(),
        _ if everything => "; with the recorded ones these are all inputs the limits allow".into(),
        Some(n) => format!("; the limits allow {n} inputs, and only {} were tried or recorded", cases.len() + found),
        None => format!("; only {found} of the {count} asked for could be made"),
    };
    let mut check = tally_check(p, "held-out", &mut t, &format!(", none of them recorded, seed {seed}{short}"));
    // Countable, and still not all of them: that is a gap and not the end of the inputs.
    if found < count && all.is_some() && !everything && check.state == State::Pass {
        check.state = State::Fail;
        check.fix = Some("Run it again with a higher --count or without a seed; if it stays so, report it".into());
    }
    Ok(check)
}

// ---- speed ----

const ROUNDS: usize = 11;
const ROUND_NS: f64 = 20e6;

pub struct Speed {
    /// Original over port, one per round, sorted.
    ratios: Vec<f64>,
    original_ns: f64,
    batch_ns: f64,
    single_ns: f64,
    empty_ns: f64,
    batch: usize,
}

fn median(v: &mut [f64]) -> f64 {
    v.sort_by(f64::total_cmp);
    v[v.len() / 2]
}

impl Speed {
    /// Three rounds out of four reached at least this.
    fn floor(&self) -> f64 {
        self.ratios[self.ratios.len() / 4]
    }

    fn data(&self, needed: f64) -> Json {
        let r = &self.ratios;
        let short = |x: f64| (x * 100.0).round() / 100.0;
        json!({
            "needed": needed, "reached": short(self.floor()), "median": short(r[r.len() / 2]), "lowest": short(r[0]), "highest": short(r[r.len() - 1]),
            "original_ns": short(self.original_ns), "batch": self.batch, "batch_ns": short(self.batch_ns), "single_ns": short(self.single_ns), "empty_call_ns": short(self.empty_ns),
        })
    }

    fn report(&self) -> String {
        format!(
            "{:.2}x in at least 3 of 4 rounds; per case {:.1} ns in batches of {}, {:.1} ns alone, original {:.1} ns by its own clock",
            self.floor(), self.batch_ns, self.batch, self.single_ns, self.original_ns
        )
    }
}

/// `Err(text)` when the speed could not be measured. The port's timed answers are checked as well.
fn measure(p: &Project, lib: &Path) -> Res<Result<Speed, String>> {
    let cases: Vec<Case> = load_cases(p)?.into_iter().filter(|c| matches!(c.answer, Answer::Value(_))).take(p.batch).collect();
    if cases.is_empty() {
        return Ok(Err("no recorded input has an answer to time".into()));
    }
    let n = cases.len() as f64;
    let args: Vec<&[Value]> = cases.iter().map(|c| c.args.as_slice()).collect();
    let list: Json = args.iter().map(|a| args_json(p, a)).collect();
    let mut original = Original::start(p)?;
    let Some(first) = original.bench(&list, 1)? else {
        return Ok(Err("the original does not answer {\"bench\": ..} with its own time, so there is nothing to compare with".into()));
    };
    let original_reps = (ROUND_NS / first).clamp(1.0, 1e6) as u64;
    let mut port = Port::start(p, lib);
    let mut time = |op: Op, reps: u32| -> Result<(f64, Vec<u8>), Fault> {
        let sent: &[&[Value]] = if op == Op::Empty { &[] } else { &args };
        port.ask(op, sent, reps).map(|(ns, out)| (ns.max(1) as f64 / f64::from(reps), out))
    };
    let mut fit = |op: Op| time(op, 3).map(|(ns, _)| (ROUND_NS / ns).clamp(1.0, 1e7) as u32);
    let (batch_reps, single_reps, empty_reps) = match (fit(Op::Batch), fit(Op::Single), fit(Op::Empty)) {
        (Ok(a), Ok(b), Ok(c)) => (a, b, c),
        (Err(e), ..) | (_, Err(e), _) | (.., Err(e)) => return Ok(Err(e.to_string())),
    };
    let (mut ratios, mut o, mut b, mut s, mut e) = (vec![], vec![], vec![], vec![], vec![]);
    for _ in 0..ROUNDS {
        let Some(ns) = original.bench(&list, original_reps)? else { return Ok(Err("the original stopped answering bench requests".into())) };
        let o_ns = ns / original_reps as f64;
        let round = time(Op::Batch, batch_reps).and_then(|b| Ok((b, time(Op::Single, single_reps)?, time(Op::Empty, empty_reps)?)));
        let ((b_ns, out), (s_ns, _), (e_ns, _)) = match round {
            Ok(r) => r,
            Err(e) => return Ok(Err(e.to_string())),
        };
        let right = decode(&out, cases.len(), &p.sig.ret)
            .is_some_and(|got| got.iter().zip(&cases).all(|(g, c)| matches!(&c.answer, Answer::Value(w) if g.same(w, p.floats))));
        if !right {
            return Ok(Err("the port gave other answers in a batch than the recording, so its time means nothing".into()));
        }
        ratios.push(o_ns / b_ns);
        o.push(o_ns / n);
        b.push(b_ns / n);
        s.push(s_ns / n);
        e.push(e_ns);
    }
    ratios.sort_by(f64::total_cmp);
    Ok(Ok(Speed {
        ratios, original_ns: median(&mut o), batch_ns: median(&mut b), single_ns: median(&mut s), empty_ns: median(&mut e), batch: cases.len(),
    }))
}

fn check_speed(p: &Project, lib: &Path) -> Res<Check> {
    Ok(match measure(p, lib)? {
        Ok(s) => {
            let mut c = Check::new("speed", s.floor() >= p.min_speedup, format!("needs {:.2}x, got {}", p.min_speedup, s.report()));
            c.counts = Some(s.data(p.min_speedup));
            if c.state == State::Pass {
                c
            } else if s.batch_ns < 4.0 * s.empty_ns.max(20.0) || s.single_ns > 2.0 * s.batch_ns {
                c.fix("The call costs more than the work: move a larger piece to Blood, or keep the original")
            } else {
                c.fix("Avoid copies and new lists inside loops and pass numbers instead of text, or keep the original").at(place_of(p, &p.name))
            }
        }
        Err(why) => Check::not_run("speed", &why).fix("Make the original answer {\"bench\": .., \"reps\": ..} with {\"ns\": ..}, and the port answer every recorded input"),
    })
}

// ---- commands ----

/// `windows` is where to put a bundle for a Windows PC.
pub fn build_command(p: &Project, windows: Option<&Path>) -> Res<Report> {
    let c = Compiler::find(&p.compiler)?;
    let mut r = report(build(p, &c, windows)?);
    r.data.insert("compiler".into(), c.json());
    Ok(r)
}

pub fn link_command(p: &Project, bundle: &Path) -> Res<Report> {
    Ok(report(link(p, bundle)?))
}

fn report(b: crate::blood::Build) -> Report {
    let mut r = Report::from_checks(b.steps);
    if let Some(lib) = b.lib {
        r.data.insert("library".into(), json!(lib.display().to_string()));
        r.message = Some(format!("library: {}", lib.display()));
    }
    r
}

pub fn diff(p: &Project) -> Res<Report> {
    let mut r = Report::from_checks(vec![check_recorded(p, &built(p)?)?]);
    r.not_tested.push(format!("whether {CASES} is honest, and anything outside it; `gate` checks more"));
    Ok(r)
}

pub fn fuzz(p: &Project, count: usize, seed: u64) -> Res<Report> {
    let mut r = Report::from_checks(vec![check_held_out(p, &built(p)?, count, seed)?]);
    r.data.insert("seed".into(), json!(seed));
    r.not_tested.push("any input not counted above".into());
    Ok(r)
}

pub fn bench(p: &Project) -> Res<Report> {
    Ok(match measure(p, &built(p)?)? {
        Ok(s) => {
            let mut r = Report::new().say(s.report());
            r.data.insert("speed".into(), s.data(p.min_speedup));
            r
        }
        Err(why) => Report::from_checks(vec![Check::not_run("speed", &why)]),
    })
}

/// Where the library comes from.
pub enum Source<'a> {
    Compiler(Compiler),
    /// Objects that `build --windows` made on another machine.
    Bundle(&'a Path),
}

/// Runs every check that can run, prints each as it ends, and starts from a fresh build.
pub fn gate_checks(p: &Project, source: &Source, seed: u64) -> Res<Vec<Check>> {
    let mut checks: Vec<Check> = Vec::new();
    let mut add = |c: Check| checks.push(c);
    let before = fingerprint(p)?;
    let recording = load_cases(p).and_then(|cases| Ok((check_recording(p, &cases)?, check_literals(p, &cases)?)));
    match recording {
        Ok((r, l)) => {
            add(r);
            add(l);
        }
        Err(Stop::Failed(why)) => {
            add(Check::new("recording", false, why));
            add(Check::not_run("literals", "needs a readable recording"));
        }
        Err(other) => return Err(other),
    }
    add(check_sources(p)?);
    let b = match source {
        Source::Compiler(c) => build(p, c, None)?,
        Source::Bundle(dir) => link(p, dir)?,
    };
    add(build_check(&b, match source {
        Source::Compiler(c) => format!("blood check, test and build succeeded ({})", c.version),
        Source::Bundle(_) => b.steps.iter().map(|s| s.summary.as_str()).collect::<Vec<_>>().join("; "),
    }));
    // A check that dies half-way is a failed check, and the others still run.
    let settle = |name: &'static str, c: Res<Check>| match c {
        Err(Stop::Failed(why)) => Ok(Check::new(name, false, why)),
        other => other,
    };
    add(check_recursion(p, &b));
    match &b.lib {
        Some(lib) => {
            add(settle("recorded", check_recorded(p, lib))?);
            add(settle("held-out", check_held_out(p, lib, p.held_out, seed))?);
            add(settle("speed", check_speed(p, lib))?);
        }
        None => {
            for name in ["recorded", "held-out", "speed"] {
                add(Check::not_run(name, "the port did not build"));
            }
        }
    }
    let same = fingerprint(p)? == before;
    add(Check::new("unchanged", same, if same { "the port, the original and the recording did not change during the run".into() } else { "a file changed while the gate ran".into() }));
    Ok(checks)
}

/// All steps of a build as one check; the first one that failed explains it.
pub fn build_check(b: &crate::blood::Build, good: String) -> Check {
    let bad = b.steps.iter().find(|s| s.state != State::Pass);
    let mut check = Check::new("build", b.lib.is_some(), bad.map_or(good, |s| format!("{} failed: {}", s.name, s.summary)));
    if let Some(s) = bad {
        (check.log, check.cause, check.fix, check.at) = (s.log.clone(), s.cause.clone(), s.fix.clone(), s.at.clone());
    }
    check
}

fn fingerprint(p: &Project) -> Res<String> {
    let of = |f: &str| std::fs::read(p.dir.join(f)).map(|b| sha(&b)).unwrap_or_default();
    Ok(format!("{} {:?} {} {} {} {}", p.port_hash()?, p.original_hashes()?, of(CASES), of(LOCK), of(CONFIG), of(INPUTS)))
}

pub fn gate(p: &Project, bundle: Option<&Path>, seed: Option<u64>) -> Res<Report> {
    let source = match bundle {
        Some(dir) => Source::Bundle(dir),
        None => Source::Compiler(Compiler::find(&p.compiler)?),
    };
    let used = seed.unwrap_or_else(crate::random_seed);
    let mut r = Report::from_checks(gate_checks(p, &source, used)?);
    if r.exit == 0 {
        r.verdict = "pass";
    }
    r.data.insert("seed".into(), json!(used));
    r.data.insert("fingerprint".into(), json!(fingerprint(p)?));
    let floats = match p.floats {
        FloatRule::Exact => "same bits; any NaN equals any NaN".to_string(),
        FloatRule::Relative(t) => format!("may differ by {t:e} of their size; 0.0 equals -0.0"),
    };
    r.data.insert("floats".into(), json!(floats));
    let n = &mut r.not_tested;
    n.push("inputs not counted above: this is testing, not a proof".into());
    n.push("whether the original itself is right".into());
    if p.domain.describe() != "none" {
        n.push(format!("inputs outside the limits in {CONFIG}: {}", p.domain.describe()));
    }
    let lock: Json = std::fs::read(p.dir.join(LOCK)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    for (key, what) in [("original", "the original"), ("settings", "the settings, such as the limits,")] {
        if let Some(times) = lock["again"][key].as_u64().filter(|t| *t > 0) {
            n.push(format!("whether it was right that {what} changed and the answers were recorded again ({times}x)"));
        }
    }
    if matches!(p.floats, FloatRule::Relative(_)) {
        n.push(format!("floats: they {floats}"));
    }
    if seed.is_some() {
        n.push("new inputs: the seed was given, so run gate once more without --seed".into());
    }
    n.push("another CPU, system or compiler; several threads at once; recursion inside Blood's library".into());
    n.push("the speed inside the real program".into());
    match &source {
        Source::Compiler(c) => {
            r.data.insert("compiler".into(), c.json());
        }
        Source::Bundle(dir) => {
            r.data.insert("compiler".into(), read_bundle(dir)?["compiler"].clone());
            r.not_tested.push("that `blood check` and `blood test` passed: that is the bundle's word".into());
        }
    }
    if !LOCKED_DOWN {
        r.not_tested.push("whether the port opens files or starts programs (only blocked on Linux x86-64)".into());
    }
    Ok(r)
}

/// Where the project stands, and the one thing to do. `Err` text is an edit, not a command.
pub fn next_step(dir: &Path) -> (String, Option<String>, Option<String>) {
    let cmd = |w: &str| Some(command(dir, w));
    let p = match Project::load(dir) {
        Ok(p) => p,
        Err(Stop::Usage(e) | Stop::Failed(e) | Stop::NoCompiler(e)) if dir.join(CONFIG).exists() => {
            return ("the project file is not usable".into(), Some(format!("{CONFIG}: {e}")), cmd("next"));
        }
        Err(_) => return ("there is no project here".into(), None, cmd("new NAME --kind library '(a: u64) -> u64'")),
    };
    if p.kind != Kind::Port {
        return crate::newcode::next_step(&p);
    }
    let missing: Vec<&String> = p.files.iter().filter(|f| !p.dir.join(f).is_file()).collect();
    if let Some(f) = missing.first() {
        return ("the original is missing".into(), Some(format!("write {f}, or point \"original\" in {CONFIG} at your program")), cmd("doctor"));
    }
    let lock: Option<Json> = std::fs::read(p.dir.join(LOCK)).ok().and_then(|b| serde_json::from_slice(&b).ok());
    let cases = std::fs::read(p.dir.join(CASES)).map(|b| sha(&b)).unwrap_or_default();
    let recorded = lock.is_some_and(|l| l["cases"] == cases && l["settings"] == p.settings && p.original_hashes().is_ok_and(|h| l["original"] == json!(h)));
    if !recorded {
        return ("there is no recording that fits the original and the project file".into(), None, cmd("record"));
    }
    let port = p.port_files().unwrap_or_default();
    let unwritten = port.iter().find_map(|(path, b)| {
        let line = String::from_utf8_lossy(b).lines().position(|l| l.trim_start().starts_with("TODO"))?;
        Some(format!("port/{path}:{}", line + 1))
    });
    if unwritten.is_some() || place_of(&p, &p.name).is_none() {
        let place = unwritten.unwrap_or_else(|| "port/src/port.blood".into());
        return ("the port is not written yet".into(), Some(format!("{place}: write `pub fn {}`, following {}", p.name, p.files.join(", "))), cmd("build"));
    }
    last_gate(&p, fingerprint(&p).ok(), "port")
}

/// What the last `gate` said, if nothing changed since.
pub fn last_gate(p: &Project, now: Option<String>, what: &str) -> (String, Option<String>, Option<String>) {
    let cmd = |w: &str| Some(command(&p.dir, w));
    let last: Option<Json> = std::fs::read(crate::report::details(p, "gate")).ok().and_then(|b| serde_json::from_slice(&b).ok());
    let last = last.filter(|l| now.is_some_and(|f| l["data"]["fingerprint"] == f));
    match last {
        Some(l) if l["verdict"] == "pass" => (format!("the last gate passed and nothing changed since; the {what} is done"), None, None),
        Some(l) => {
            let todo = l["todo"].as_str().map(String::from);
            ("the last gate did not pass and nothing changed since".into(), todo, l["next"].as_str().map(String::from).or(cmd("gate")))
        }
        None if p.kind == Kind::Port && Compiler::find(&p.compiler).is_err() => {
            ("there is no Blood compiler here".into(), Some("run `gate` where Blood is, or `build --windows DIR` there and bring DIR here".into()), cmd("gate --bundle DIR"))
        }
        None => (format!("the {what} is written and not yet checked as it is now"), None, cmd("gate")),
    }
}
