//! New code has no original to be compared with. Its judge is what was written down before it: examples with
//! their right answers, and rules that hold for every input. This file checks the code against them, and then
//! checks them: mistakes are planted in the code, and an example or a rule must notice each one that shows.

use crate::blood::{Compiler, Shop, TEST_FILE, build, build_rules, built, has_tests, manifest};
use crate::checks::{self, check_recursion, check_sources, place_of};
use crate::diagnose::{Wrong, advise};
use crate::hints;
use crate::host::{Fault, LOCKED_DOWN, Port};
use crate::inputs::{Literals, Maker, Rng};
use crate::original::{Answer, Original, args_json};
use crate::plant::{Mistake, Source};
use crate::program;
use crate::project::{CONFIG, Kind, Project, RULES, read, sha, write};
use crate::report::{Check, Report, State, command};
use crate::types::{Signature, Type, Value, is_name};
use crate::{Res, Stop, failed, usage};
use serde_json::{Value as Json, json};
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;

pub const EXAMPLES: &str = "examples.jsonl";
pub const LOCKED: &str = "examples.lock";
/// Places no input reaches, each with a reason. Few are allowed, and the report names every one.
pub const ACCEPTED: &str = "accepted.jsonl";

// The bar. It is the same for every project, and no setting lowers it.
const EXAMPLES_NEEDED: usize = 5;
const FAILED_NEEDED: usize = 5;
const MISTAKES: usize = 100;
const MISTAKES_IN_PROGRAM: usize = 60;

/// Each run of a program is a process of its own, so a planted mistake there meets fewer of the new inputs.
const RUNS_PER_MISTAKE: usize = 100;
/// Shown in the report; the details file has all.
const NAMED: usize = 8;
/// Inputs a planted mistake still meets after it was caught, to see which other rules object to it as well.
const AFTER_CAUGHT: usize = 40;

// ---- a new project ----

fn empty_value(t: &Type) -> String {
    match t {
        Type::Int { .. } => "0".into(),
        Type::F32 | Type::F64 => "0.0".into(),
        Type::Bool => "false".into(),
        Type::Str => "\"\"".into(),
        Type::List(_) => "Vec.new()".into(),
        Type::Maybe(_) => ".None".into(),
        Type::Record(name, f) => {
            let f: Vec<String> = f.iter().map(|(n, t)| format!("{n}: {}", empty_value(t))).collect();
            format!("{name} {{ {} }}", f.join(", "))
        }
    }
}

const PROGRAM: &str = r#"namespace NAME

pub fn main() -> u8 needs { std.sys.Env, std.sys.Fs, std.sys.Stdio } {
    // TODO write the program; the number it returns is its exit code
    std.sys.Stdio.eprintln("usage: NAME")
    2
}
"#;

/// Code that compiles and does nothing yet.
pub fn empty_code(p: &Project) -> Res<String> {
    let name = &p.name;
    let own = |s: String| s.replace(&format!("{name}."), "");
    Ok(if p.kind == Kind::Program {
        PROGRAM.replace("NAME", &p.name)
    } else {
        let mut text = format!("namespace {name}\n");
        for (record, fields) in p.record_types()? {
            let fields: Vec<String> = fields.iter().map(|(n, t)| format!("pub {n}: {}", own(t.blood_owned()))).collect();
            text += &format!("\npub struct {record} {{ {} }}\n", fields.join(", "));
        }
        let args: Vec<String> = p.sig.args.iter().map(|(n, t)| format!("{n}: {}", own(t.blood_param()))).collect();
        let (ret, value) = (own(p.sig.ret.blood_owned()), own(empty_value(&p.sig.ret)));
        text + &format!("\npub fn {name}({}) -> {ret} {{\n    // TODO write it\n    {value}\n}}\n", args.join(", "))
    })
}

/// Writes a project whose code compiles and does nothing yet.
pub fn new(parent: &Path, name: &str, kind: Kind, signature: Option<&str>, records: serde_json::Map<String, Json>) -> Res<Report> {
    let dir = parent.join(name);
    if !is_name(name) {
        return Err(usage(format!("`{name}` is not a usable name (lower case, digits, _)")));
    }
    if dir.exists() {
        return Err(usage(format!("{} exists already", dir.display())));
    }
    let mut config = json!({"kind": if kind == Kind::Program { "program" } else { "library" }, "name": name});
    match (kind, signature) {
        (Kind::Program, None) => {}
        (Kind::Program, Some(_)) => return Err(usage("a program has no signature: it gets arguments, standard input and files".into())),
        (_, None) => return Err(usage(format!("a library needs a signature: new {name} '(a: u64, b: u64) -> u64'"))),
        (_, Some(s)) => config["signature"] = json!(s),
    }
    if !records.is_empty() {
        config["records"] = Json::Object(records);
    }
    config["domain"] = json!({});
    // Read as a project before anything is written, so that a mistake leaves nothing behind.
    let p = Project::from_json(&dir, &config)?;
    let code = empty_code(&p)?;
    let args: Vec<String> = p.sig.args.iter().chain([&("answer".to_string(), p.sig.ret.clone())]).map(|(n, t)| format!("{n}: {}", t.blood_param())).collect();
    let rules = format!(
        "namespace rules\n\n// TODO say what must hold for every input, one function per rule:\n// pub fn rule_what_must_hold({}) -> bool {{ .. }}\n",
        args.join(", ")
    );
    write(&dir.join(CONFIG), &format!("{config:#}\n"))?;
    write(&dir.join("package.blood"), &manifest(kind, name))?;
    write(&dir.join(format!("src/{name}.blood")), &code)?;
    write(&dir.join(RULES), &rules)?;
    write(&dir.join("AGENTS.md"), &include_str!("../templates/AGENTS.md").replace("NAME", name))?;
    write(&dir.join(".gitignore"), ".work/\n.blood/\n")?;
    write(&dir.join(".gitattributes"), "* text=auto eol=lf\n")?;
    let mut r = Report::new().say(format!("wrote {}; it compiles and does nothing yet", dir.display()));
    let step = checks::next_step(&dir);
    (r.todo, r.next) = (step.1, step.2);
    Ok(r)
}

// ---- examples ----

pub struct Example {
    pub args: Vec<Value>,
    pub ok: Value,
    why: String,
}

fn key(p: &Project, args: &[Value]) -> String {
    args_json(p, args).to_string()
}

fn load_examples(p: &Project) -> Res<Vec<Example>> {
    let form = "{\"args\": [..], \"ok\": .., \"why\": \"how you know\"}";
    let text = read(&p.dir.join(EXAMPLES)).map_err(|_| failed(format!("no {EXAMPLES}: one line per example, {form}")))?;
    let text = String::from_utf8(text).map_err(|e| failed(format!("{EXAMPLES}: {e}")))?;
    let mut out: Vec<Example> = Vec::new();
    for (i, line) in text.lines().enumerate().filter(|(_, l)| !l.trim().is_empty()) {
        let bad = |e: String| failed(format!("{EXAMPLES} line {}: {e}", i + 1));
        let j: Json = serde_json::from_str(line).map_err(|e| bad(e.to_string()))?;
        let keys: BTreeSet<&str> = j.as_object().into_iter().flatten().map(|(k, _)| k.as_str()).collect();
        if !keys.contains("args") || !keys.contains("ok") || keys.iter().any(|k| !["args", "ok", "why"].contains(k)) {
            return Err(bad(format!("must be {form}")));
        }
        let args = checks::parse_args(p, &j["args"]).map_err(bad)?;
        let ok = Value::from_json(&j["ok"], &p.sig.ret).map_err(bad)?;
        if p.kind == Kind::Program {
            for list in [args.get(2), if let Value::Record(r) = &ok { r.get(2) } else { None }].into_iter().flatten() {
                let Value::List(files) = list else { continue };
                for f in files {
                    if let Value::Record(r) = f
                        && let Value::Str(n) = &r[0]
                        && !n.split('/').all(program::is_file_name)
                    {
                        return Err(bad(format!("`{n}` is not a plain file name")));
                    }
                }
            }
        }
        if out.iter().any(|e| key(p, &e.args) == key(p, &args)) {
            return Err(bad("this input is already in the file; the same input twice proves nothing".into()));
        }
        out.push(Example { args, ok, why: j["why"].as_str().unwrap_or_default().trim().to_string() });
    }
    Ok(out)
}

/// `examples.lock`: which examples were locked when, and what the code of that moment made of them.
fn load_lock(p: &Project) -> Res<Option<Json>> {
    let Ok(bytes) = std::fs::read(p.dir.join(LOCKED)) else { return Ok(None) };
    let bad = || failed(format!("{LOCKED} was edited by hand; restore it, only `lock` writes it"));
    let mut j: Json = serde_json::from_slice(&bytes).map_err(|_| bad())?;
    let sum = j.as_object_mut().and_then(|o| o.remove("sha256"));
    if sum != Some(json!(sha(j.to_string().as_bytes()))) || !j["locks"].is_array() || !j["changed"].is_array() {
        return Err(bad());
    }
    Ok(Some(j))
}

fn list<'a>(j: &'a Json, key: &str) -> &'a [Json] {
    j[key].as_array().map_or(&[], Vec::as_slice)
}

/// What stands in the lock now, by input.
fn locked_now(lock: &Json) -> BTreeMap<String, Json> {
    let mut now = BTreeMap::new();
    for (i, l) in list(lock, "locks").iter().enumerate() {
        for gone in list(lock, "changed").iter().filter(|c| c["lock"] == i + 1 && c["now"].is_null()) {
            now.remove(&gone["args"].to_string());
        }
        for e in list(l, "examples") {
            now.insert(e["args"].to_string(), e["ok"].clone());
        }
    }
    now
}

/// Inputs whose locked answer is gone or another one, and examples that are not locked.
fn drift(p: &Project, examples: &[Example], lock: &Json) -> (Vec<Json>, Vec<usize>) {
    let now = locked_now(lock);
    let have: BTreeMap<String, Json> = examples.iter().map(|e| (key(p, &e.args), e.ok.to_json(&p.sig.ret))).collect();
    let mut changed = Vec::new();
    for (args, was) in &now {
        let new = have.get(args);
        if new != Some(was) {
            let args: Json = serde_json::from_str(args).unwrap_or_default();
            changed.push(json!({"args": args, "was": was, "now": new.map(|n| json!({"ok": n}))}));
        }
    }
    let open = (0..examples.len()).filter(|i| now.get(&key(p, &examples[*i].args)) != Some(&examples[*i].ok.to_json(&p.sig.ret))).collect();
    (changed, open)
}

pub fn lock(p: &Project) -> Res<Report> {
    let examples = load_examples(p)?;
    if let Some(e) = examples.iter().find(|e| e.why.is_empty()) {
        return Err(failed(format!("{EXAMPLES}: the example for {} has no \"why\": say how you know the answer", key(p, &e.args))));
    }
    let mut lock = load_lock(p)?.unwrap_or_else(|| json!({"locks": [], "changed": []}));
    let (changed, open) = drift(p, &examples, &lock);
    if changed.is_empty() && open.is_empty() {
        return Ok(Report::new().say("every example is locked already".into()));
    }
    let number = list(&lock, "locks").len() + 1;
    let compiler = Compiler::find(&p.compiler)?;
    let b = build(p, &compiler, None)?;
    let broken = b.steps.iter().find(|s| s.state != State::Pass).map(|s| s.log.first().unwrap_or(&s.summary).clone());
    let mut port = b.lib.as_ref().map(|lib| Port::start(p, lib));
    let mut rows = Vec::new();
    let mut failing = 0;
    for e in open.iter().map(|i| &examples[*i]) {
        let then = match port.as_mut().map(|port| port.answer(&e.args)) {
            Some(Ok(got)) if got.same(&e.ok, p.floats) => "right",
            Some(Ok(_)) => "wrong",
            Some(Err(Fault::NotStarted(why))) => return Err(failed(format!("the code could not be started: {why}"))),
            _ => "no answer",
        };
        failing += usize::from(then != "right");
        rows.push(json!({"args": args_json(p, &e.args), "ok": e.ok.to_json(&p.sig.ret), "then": then}));
    }
    let new = rows.len();
    let mut say = format!("lock {number}: {new} new examples, {failing} of them fail with the code as it is");
    if new > failing {
        say += &format!("; {} pass already, which does not show that the example was there first", new - failing);
    }
    if let Some(why) = broken {
        say += &format!(". The code does not build: {why}");
    }
    if !changed.is_empty() {
        say += &format!(". {} locked examples were changed or removed; `gate` will always say so", changed.len());
    }
    if let Some(l) = lock["changed"].as_array_mut() {
        l.extend(changed.into_iter().map(|mut c| {
            c["lock"] = json!(number);
            c
        }));
    }
    if let Some(l) = lock["locks"].as_array_mut() {
        l.push(json!({"examples": rows}));
    }
    lock["sha256"] = json!(sha(lock.to_string().as_bytes()));
    let lines = |rows: &[Json]| rows.iter().map(|r| format!("\n    {r}")).collect::<Vec<_>>().join(",");
    let locks: Vec<String> = list(&lock, "locks").iter().map(|l| format!("\n  {{\"examples\": [{}\n  ]}}", lines(list(l, "examples")))).collect();
    let text = format!("{{\n  \"locks\": [{}],\n  \"changed\": [{}],\n  \"sha256\": {}\n}}\n", locks.join(","), lines(list(&lock, "changed")), lock["sha256"]);
    write(&p.dir.join(LOCKED), &text)?;
    let mut r = Report::new().say(say);
    r.data.insert("lock".into(), json!({"number": number, "new": new, "failing": failing}));
    Ok(r)
}

/// "lock 1: 6 of 6 failed first" for every lock, and how many failed in all.
fn history(lock: &Json) -> (String, usize) {
    let mut all = 0;
    let rows: Vec<String> = list(lock, "locks").iter().enumerate().map(|(i, l)| {
        let e = list(l, "examples");
        let failing = e.iter().filter(|e| e["then"] != "right").count();
        all += failing;
        format!("lock {}: {failing} of {}", i + 1, e.len())
    }).collect();
    (rows.join(", "), all)
}

/// The examples as they were written down: enough of them, each with a reason, locked, and there before the code.
fn check_locked(p: &Project, examples: &[Example]) -> Res<Result<String, Check>> {
    let no = |why: String, fix: &str| Ok(Err(Check::new("examples", false, why).fix(fix)));
    if examples.len() < EXAMPLES_NEEDED {
        return no(format!("{} examples; {EXAMPLES_NEEDED} different ones are needed", examples.len()), "Add inputs whose right answer you can work out by hand, then run `lock`");
    }
    if let Some(e) = examples.iter().find(|e| e.why.is_empty()) {
        return no(format!("the example for {} has no \"why\"", key(p, &e.args)), "Say how you know the answer, without running the code");
    }
    let lock = match load_lock(p) {
        Ok(Some(l)) => l,
        Ok(None) => return no(format!("{LOCKED} is missing"), "Run `lock`, best before the code is written"),
        Err(Stop::Failed(why)) => return no(why, "Restore it from your version control"),
        Err(e) => return Err(e),
    };
    let (changed, open) = drift(p, examples, &lock);
    if !changed.is_empty() {
        return no(format!("{} locked examples were changed or removed", changed.len()), "Put them back; or, if they were wrong, run `lock`, and the report will always say so");
    }
    if !open.is_empty() {
        return no(format!("{} examples are not locked", open.len()), "Run `lock`");
    }
    let (rows, failing) = history(&lock);
    if failing < FAILED_NEEDED {
        return no(
            format!("only {failing} examples failed when they were locked ({rows}); {FAILED_NEEDED} are needed, because an answer may have been copied from code that is already there"),
            "Write examples for what the code cannot do yet, run `lock`, then write that code",
        );
    }
    Ok(Ok(format!("failed before the code was there: {rows}")))
}

// ---- running the code ----

/// `None`: not tried, because the code had hung or died too often by then.
type Got = Option<Result<Value, String>>;

/// Each hanging input costs the whole time limit.
const DEATHS: usize = 5;

fn ask_in_order(p: &Project, lib: &Path, inputs: &[&[Value]]) -> Res<Vec<Got>> {
    let mut port = Port::start(p, lib);
    let mut deaths = 0;
    inputs.iter().map(|args| {
        if deaths >= DEATHS {
            return Ok(None);
        }
        Ok(Some(match port.answer(args) {
            Ok(v) => Ok(v),
            Err(Fault::NotStarted(why)) => return Err(failed(format!("the code could not be started: {why}"))),
            Err(e) => {
                deaths += usize::from(matches!(e, Fault::Died(_)));
                Err(e.to_string())
            }
        }))
    }).collect()
}

fn workers() -> usize {
    std::thread::available_parallelism().map_or(1, |n| n.get() / 2).clamp(1, 4)
}

fn ask(p: &Project, lib: &Path, inputs: &[&[Value]]) -> Res<Vec<Got>> {
    // Runs of a program do not know of each other. Calls of a library share a process, and their order can matter.
    if p.kind != Kind::Program || inputs.len() < 8 {
        return ask_in_order(p, lib, inputs);
    }
    std::thread::scope(|scope| {
        let threads: Vec<_> = inputs.chunks(inputs.len().div_ceil(workers())).map(|part| scope.spawn(move || ask_in_order(p, lib, part))).collect();
        let mut all = Vec::new();
        for t in threads {
            all.extend(t.join().map_err(|_| failed("a thread that runs the program died".into()))??);
        }
        Ok(all)
    })
}

fn refs(v: &[Vec<Value>]) -> Vec<&[Value]> {
    v.iter().map(Vec::as_slice).collect()
}

fn check_examples(p: &Project, lib: &Path, examples: &[Example], extra: &str) -> Res<Check> {
    let inputs: Vec<&[Value]> = examples.iter().map(|e| e.args.as_slice()).collect();
    let mut wrong = Vec::new();
    let mut untried = 0;
    for (e, got) in examples.iter().zip(ask(p, lib, &inputs)?) {
        match got {
            None => untried += 1,
            Some(Ok(v)) if v.same(&e.ok, p.floats) => {}
            Some(actual) => wrong.push(Wrong { args: e.args.clone(), expected: e.ok.clone(), actual }),
        }
    }
    let right = examples.len() - wrong.len() - untried;
    let mut c = Check::new("examples", right == examples.len(), format!("{right} of {} give the expected answer{extra}", examples.len()));
    c.counts = Some(json!({"tried": examples.len() - untried, "same": right, "wrong": wrong.len(), "untried": untried}));
    if wrong.is_empty() {
        return Ok(c);
    }
    c.cases = wrong.iter().map(|w| {
        let mut j = json!({"args": args_json(p, &w.args), "expected": w.expected.to_json(&p.sig.ret)});
        match &w.actual {
            Ok(v) => j["actual"] = v.to_json(&p.sig.ret),
            Err(e) => j["error"] = json!(e),
        }
        j
    }).collect();
    let names: Vec<&str> = p.sig.args.iter().map(|(n, _)| n.as_str()).collect();
    let advice = advise(&wrong, &names);
    c.at = advice.as_ref().and_then(|a| a.at.clone()).or_else(|| place_of(p, entry(p)));
    Ok(match advice {
        Some(a) => {
            c.cause = Some(a.cause);
            c.fix(&a.fix)
        }
        None => c.fix("Follow the first case by hand through the code. If the example itself is wrong, correct it and run `lock`; the report will say so"),
    })
}

fn entry(p: &Project) -> &str {
    if p.kind == Kind::Program { "main" } else { &p.name }
}

/// The sources without the test files.
fn code_files(p: &Project) -> Res<BTreeMap<String, String>> {
    let files = p.port_files()?;
    Ok(files.into_iter().filter(|(f, _)| f.ends_with(".blood") && f != "package.blood" && !f.ends_with(TEST_FILE)).map(|(f, b)| (f, String::from_utf8_lossy(&b).into_owned())).collect())
}

/// Inputs nobody wrote down: examples with small changes, edge values, numbers and texts from the code, random ones.
fn fresh_inputs(p: &Project, examples: &[Example], count: usize, seed: u64) -> Res<Vec<Vec<Value>>> {
    let mut literals = p.original_literals()?;
    code_files(p)?.values().for_each(|text| literals.read(text));
    let mut seen: HashSet<String> = examples.iter().map(|e| key(p, &e.args)).collect();
    let mut maker = Maker { sig: &p.sig, domain: &p.domain, literals: &literals, rng: Rng(seed) };
    // Random text is seldom what a program can use; a changed example often is.
    let mut queue = maker.cases(if p.kind == Kind::Program { count / 4 } else { count / 2 }).into_iter();
    let mut out = Vec::new();
    let mut tries = 0;
    while out.len() < count && tries < count * 20 {
        tries += 1;
        let mut case = queue.next().unwrap_or_else(|| match examples.len() as u64 {
            0 => maker.case(),
            n if tries % 5 != 0 => {
                let i = maker.rng.below(n) as usize;
                maker.tweaked(&examples[i].args)
            }
            _ => maker.case(),
        });
        if tries % 4 == 0 {
            maker.echo(&mut case);
        }
        if p.kind == Kind::Program {
            program::tidy(&mut case);
        }
        if seen.insert(key(p, &case)) {
            out.push(case);
        }
    }
    Ok(out)
}

struct Fresh {
    args: Vec<Value>,
    answer: Value,
}

/// Runs every input twice, the second time in a new process and in reverse order.
fn check_fresh(p: &Project, lib: &Path, inputs: Vec<Vec<Value>>, seed: u64) -> Res<(Check, Vec<Fresh>)> {
    let first = ask(p, lib, &refs(&inputs))?;
    let failing = first.iter().flatten().any(Result::is_err);
    let backwards: Vec<&[Value]> = inputs.iter().rev().map(Vec::as_slice).collect();
    // After a trap or a hang the check has failed already.
    let mut second = if failing { vec![None; inputs.len()] } else { ask(p, lib, &backwards)? };
    second.reverse();
    let (mut cases, mut wrong, mut good, mut untried) = (Vec::new(), Vec::new(), Vec::new(), 0);
    let total = inputs.len();
    for ((args, a), b) in inputs.into_iter().zip(first).zip(second) {
        let shown = args_json(p, &args);
        match (a, b) {
            (None, _) => untried += 1,
            (Some(Err(e)), _) => {
                cases.push(json!({"args": shown, "error": e}));
                // What was expected does not matter here: the advice reads the error.
                wrong.push(Wrong { args, expected: Value::Bool(true), actual: Err(e) });
            }
            (Some(Ok(a)), Some(Ok(b))) if !a.same(&b, crate::types::FloatRule::Exact) => {
                cases.push(json!({"args": shown, "expected": a.to_json(&p.sig.ret), "actual": b.to_json(&p.sig.ret)}));
            }
            (Some(Ok(_)), Some(Err(e))) => cases.push(json!({"args": shown, "error": format!("the second time: {e}")})),
            (Some(Ok(answer)), _) => good.push(Fresh { args, answer }),
        }
    }
    let mut c = Check::new("fresh", cases.is_empty() && !good.is_empty(), format!("{} of {total} new inputs give an answer, and the same one twice; seed {seed}", good.len()));
    if untried > 0 {
        c.summary += &format!("; NOT tried: {untried} after {DEATHS} that hung or ended the process");
    }
    if total < p.held_out && p.domain.size(&p.sig).is_none() {
        c.summary += &format!("; only {total} different ones could be made");
    }
    c.counts = Some(json!({"tried": total - untried, "same": good.len(), "wrong": cases.len(), "untried": untried}));
    cases.sort_by_key(|c| c["args"].to_string().len());
    c.cases = cases;
    if c.state == State::Pass {
        return Ok((c, good));
    }
    let names: Vec<&str> = p.sig.args.iter().map(|(n, _)| n.as_str()).collect();
    match advise(&wrong, &names) {
        Some(a) => {
            c.cause = Some(a.cause);
            c.at = a.at;
            c = c.fix(&format!("{}. If this input can never come, limit \"domain\" in {CONFIG}", a.fix));
        }
        None if wrong.is_empty() => {
            c.cause = Some("the same input gave two answers".into());
            c = c.fix("Remove what depends on earlier calls, on the order of a map or on memory that was never set");
        }
        None => c = c.fix("Make the code answer these inputs, or limit \"domain\""),
    }
    Ok((c, good))
}

// ---- rules ----

struct Rules {
    names: Vec<String>,
    lib: PathBuf,
    /// The rules as a project of their own: the inputs and the answer go in, one yes or no per rule comes out.
    project: Project,
}

fn rule_names(text: &str) -> Vec<String> {
    let name = |l: &str| Some(l.trim().strip_prefix("pub fn ")?.split('(').next()?.trim().to_string());
    text.lines().filter_map(name).filter(|n| n.starts_with("rule_")).collect()
}

impl Rules {
    /// `Err` is a check that failed: the rules do not compile.
    fn build(p: &Project, c: &Compiler) -> Res<Result<Option<Rules>, Check>> {
        let names = rule_names(&std::fs::read_to_string(p.dir.join(RULES)).unwrap_or_default());
        if names.is_empty() {
            return Ok(Ok(None));
        }
        if p.sig.args.iter().any(|(n, _)| n == "answer") {
            return Err(usage("the rules get the result as `answer`, so no argument may have that name".into()));
        }
        let mut args = p.sig.args.clone();
        args.push(("answer".into(), p.sig.ret.clone()));
        let sig = Signature { args, ret: Type::List(Box::new(Type::Bool)) };
        let (step, lib) = build_rules(p, &sig, &names, c)?;
        if step.state != State::Pass {
            let mut c = Check::new("rules", false, format!("{RULES} does not compile"));
            (c.log, c.cause, c.fix, c.at) = (step.log, step.cause, step.fix, step.at);
            return Ok(Err(c));
        }
        let (given, ret) = p.sig_text.rsplit_once("->").unwrap_or_default();
        let given = given.trim().trim_end_matches(')').trim_end().trim_end_matches(',');
        let sig_text = format!("{given}, answer: {}) -> [bool]", ret.trim());
        let project = Project { kind: Kind::Library, sig, sig_text, ..p.clone() };
        Ok(Ok(Some(Rules { names, lib, project })))
    }

    /// The rules this answer breaks. A rule that traps does not hold either.
    fn broken(&self, port: &mut Port, args: &[Value], answer: &Value) -> Res<Vec<usize>> {
        let mut all = args.to_vec();
        all.push(answer.clone());
        match port.answer(&all) {
            Ok(Value::List(v)) => Ok((0..v.len()).filter(|i| matches!(v[*i], Value::Bool(false))).collect()),
            Err(Fault::NotStarted(why)) => Err(failed(format!("the rules could not be started: {why}"))),
            Err(e) => {
                let text = e.to_string();
                let named: Vec<usize> = (0..self.names.len()).filter(|i| text.contains(&format!("rules.{} ", self.names[*i]))).collect();
                Ok(if named.is_empty() { (0..self.names.len()).collect() } else { named })
            }
            Ok(_) => Err(failed("the rules answered with something else than yes or no".into())),
        }
    }
}

/// Lines with some substance that stand in the code and in the rules. A rule that calculates the answer the way
/// the code does agrees with every mistake in it.
fn repeated(code: &str, rules: &str) -> usize {
    let lines = |s: &str| -> HashSet<String> {
        s.lines().map(|l| l.split("//").next().unwrap_or_default().split_whitespace().collect::<String>()).filter(|l| l.len() >= 16).collect()
    };
    lines(code).intersection(&lines(rules)).count()
}
const REPEATED: usize = 3;

fn check_rules(p: &Project, rules: Option<&Rules>, examples: &[Example], fresh: &[Fresh]) -> Res<Check> {
    let mut c = Check::new("rules", true, String::new());
    let mut parts = Vec::new();
    if let Some(r) = rules {
        let same = repeated(&code_files(p)?.into_values().collect::<Vec<_>>().join("\n"), &String::from_utf8_lossy(&read(&p.dir.join(RULES))?));
        if same > REPEATED {
            return Ok(Check::new("rules", false, format!("{same} lines of {RULES} also stand in the code; {REPEATED} are tolerated"))
                .fix("A rule says what must hold about the answer; it does not calculate the answer the same way again"));
        }
        let mut port = Port::start(&r.project, &r.lib);
        let given = examples.iter().map(|e| (&e.args, &e.ok, "expected in the example")).chain(fresh.iter().map(|f| (&f.args, &f.answer, "the code's answer")));
        for (args, answer, whose) in given {
            for i in r.broken(&mut port, args, answer)? {
                c.cases.push(json!({"args": args_json(p, args), "error": format!("{} does not hold for {}, {whose}", r.names[i], answer.to_json(&p.sig.ret))}));
            }
        }
        parts.push(format!("{} rules hold on {} examples and {} new inputs", r.names.len(), examples.len(), fresh.len()));
    }
    if !p.command.is_empty() {
        let mut original = Original::start(p)?;
        for f in fresh {
            match original.answer(&f.args)? {
                Answer::Value(v) if v.same(&f.answer, p.floats) => {}
                Answer::Value(v) => c.cases.push(json!({"args": args_json(p, &f.args), "expected": v.to_json(&p.sig.ret), "actual": f.answer.to_json(&p.sig.ret)})),
                Answer::Refused(why) => c.cases.push(json!({"args": args_json(p, &f.args), "error": format!("the second version refuses it: {why}")})),
            }
        }
        parts.push(format!("the second version gives the same answer on {} new inputs", fresh.len()));
    }
    if parts.is_empty() {
        return Ok(Check::new("rules", false, format!("{RULES} has no rule, and there is no second version to compare with"))
            .fix(&format!("Write `pub fn rule_..({}, answer: ..) -> bool` in {RULES}: what must hold for every input, whatever the answer is", p.sig.args.iter().map(|a| a.0.as_str()).collect::<Vec<_>>().join(", "))));
    }
    c.summary = parts.join("; ");
    if !c.cases.is_empty() {
        c.state = State::Fail;
        c.summary = format!("{} answers break a rule or differ from the second version, on {} examples and {} new inputs", c.cases.len(), examples.len(), fresh.len());
        c.cases.sort_by_key(|c| c.to_string().len());
        return Ok(c.fix("Either the code or the rule is wrong: work out the first case by hand").at(place_of(p, entry(p))));
    }
    Ok(c)
}

// ---- are the examples and rules any good? ----

struct Judge<'a> {
    /// With a short time limit, because a planted endless loop must not take long.
    quick: Project,
    /// With the project's own limit. Only this one decides that something hangs: on a busy machine an honest run can be slow.
    patient: &'a Project,
    examples: &'a [Example],
    fresh: &'a [Fresh],
    rules: Option<&'a Rules>,
    /// Per rule: it has objected to a planted mistake.
    useful: Vec<AtomicBool>,
}

#[derive(Debug, PartialEq)]
enum Verdict {
    Refused,
    /// No input shows a difference.
    Same,
    /// And by what.
    Noticed(String),
    /// An input that shows it, as short as could be found.
    Missed(Json),
}

impl Judge<'_> {
    fn judge(&self, lib: &Path) -> Res<Verdict> {
        let p = &self.quick;
        let mut port = Port::start(p, lib);
        let mut rule_port = self.rules.map(|r| Port::start(&r.project, &r.lib));
        let mut noticed = false;
        let mut by = String::new();
        let mut shows: Option<Json> = None;
        let mut left = AFTER_CAUGHT;
        let known = self.examples.iter().map(|e| (&e.args, &e.ok, true)).chain(self.fresh.iter().map(|f| (&f.args, &f.answer, false)));
        for (args, right, example) in known {
            if noticed {
                if left == 0 || self.useful.iter().all(|u| u.load(Ordering::Relaxed)) {
                    break;
                }
                left -= 1;
            }
            let mut answer = port.answer(args);
            if matches!(&answer, Err(Fault::Died(why)) if why.contains("no answer within")) {
                answer = Port::start(self.patient, lib).answer(args);
            }
            let got = match answer {
                Ok(v) if v.same(right, p.floats) => continue,
                Ok(v) => v,
                Err(Fault::NotStarted(why)) => return Err(failed(format!("the code with a planted mistake could not be started: {why}"))),
                // A trap or a hang fails `examples` or `fresh`.
                Err(e) => return Ok(Verdict::Noticed(format!("{}: {e}", args_json(p, args)))),
            };
            if (example || !p.command.is_empty()) && !noticed {
                noticed = true;
                by = format!("{}: got {}, expected {}", args_json(p, args), got.to_json(&p.sig.ret), right.to_json(&p.sig.ret));
            }
            if let (Some(r), Some(port)) = (self.rules, &mut rule_port)
                && (!noticed || !self.useful.iter().all(|u| u.load(Ordering::Relaxed)))
            {
                for i in r.broken(port, args, &got)? {
                    self.useful[i].store(true, Ordering::Relaxed);
                    if !noticed {
                        noticed = true;
                        by = format!("{}: {} does not hold for {}", args_json(p, args), r.names[i], got.to_json(&p.sig.ret));
                    }
                }
            }
            let shown = args_json(p, args);
            if !noticed && shows.as_ref().is_none_or(|s| s.to_string().len() > shown.to_string().len()) {
                shows = Some(shown);
            }
        }
        Ok(match shows {
            _ if noticed => Verdict::Noticed(by),
            Some(args) => Verdict::Missed(args),
            None => Verdict::Same,
        })
    }
}

/// Which blocks the examples and the fresh inputs enter, and which only the project's own tests do.
struct Reach {
    never: BTreeSet<usize>,
    tests_only: BTreeSet<usize>,
    /// The compiler did not take a marker there, so nobody knows.
    unknown: BTreeSet<usize>,
}

fn reach(p: &Project, c: &Compiler, source: &Source, inputs: [Vec<&[Value]>; 2]) -> Res<Reach> {
    let mut shop = Shop::open(p, c, "marks")?;
    let mut open: BTreeSet<usize> = (0..source.blocks.len()).collect();
    let mut unknown = BTreeSet::new();
    // First the examples, which reach most of it, then only what is left: a marker inside a loop prints a lot.
    for inputs in &inputs {
        let lib = loop {
            if open.is_empty() {
                return Ok(Reach { never: open, tests_only: BTreeSet::new(), unknown });
            }
            let marked = source.marked(&open.iter().copied().collect::<Vec<_>>());
            for (path, text) in &marked {
                shop.put(path, text)?;
            }
            match shop.build()? {
                Ok(lib) => break lib,
                Err(said) => {
                    let place = hints::read(&said).1;
                    let guilty = place.as_deref().and_then(|p| p.rsplit_once(':')).and_then(|(file, line)| source.marker_above(marked.get(file)?, line.parse().ok()?));
                    match guilty.filter(|b| open.contains(b)) {
                        Some(b) => {
                            open.remove(&b);
                            unknown.insert(b);
                        }
                        None => return Err(failed(format!("the code does not build with markers in it: {}", said.lines().next().unwrap_or_default()))),
                    }
                }
            }
        };
        let mut port = Port::start(p, &lib);
        for args in inputs {
            if let Err(Fault::NotStarted(why)) = port.answer(args) {
                return Err(failed(format!("the marked code could not be started: {why}")));
            }
        }
        for b in source.heard(&port.listen()) {
            open.remove(&b);
        }
    }
    let mut tests_only = BTreeSet::new();
    if !open.is_empty() && has_tests(p)? {
        for (path, text) in source.marked(&open.iter().copied().collect::<Vec<_>>()) {
            shop.put(&path, &text)?;
        }
        tests_only = source.heard(&shop.test()?.1).into_iter().filter(|b| open.remove(b)).collect();
    }
    Ok(Reach { never: open, tests_only, unknown })
}

/// `accepted.jsonl`: `{"at": "src/x.blood:12", "why": "disk full"}`
fn load_accepted(p: &Project) -> Res<Vec<(String, String)>> {
    let text = std::fs::read_to_string(p.dir.join(ACCEPTED)).unwrap_or_default();
    text.lines().enumerate().filter(|(_, l)| !l.trim().is_empty()).map(|(i, l)| {
        let j: Json = serde_json::from_str(l).unwrap_or_default();
        match (j["at"].as_str(), j["why"].as_str().map(str::trim).filter(|w| !w.is_empty())) {
            (Some(at), Some(why)) => Ok((at.to_string(), why.to_string())),
            _ => Err(failed(format!("{ACCEPTED} line {}: must be {{\"at\": \"src/file.blood:12\", \"why\": \"the reason\"}}", i + 1))),
        }
    }).collect()
}

struct Strength {
    check: Check,
    useless: Vec<String>,
    notes: Vec<String>,
}

fn check_strength(p: &Project, c: &Compiler, examples: &[Example], fresh: &[Fresh], rules: Option<&Rules>) -> Res<Strength> {
    // Not the gate's seed, which is known: code that could guess the markers could print them itself.
    let source = Source::read(code_files(p)?, crate::random_seed());
    let some = |v: &BTreeSet<usize>, m: &Mistake| m.block.is_some_and(|b| v.contains(&b));
    let place = |b: usize| format!("{}:{}", source.blocks[b].file, source.blocks[b].line);
    let quick = Project { timeout: p.timeout.min(Duration::from_secs(3)), ..p.clone() };
    let inputs: Vec<&[Value]> = examples.iter().map(|e| e.args.as_slice()).collect();
    let more: Vec<&[Value]> = inputs.iter().copied().chain(fresh.iter().map(|f| f.args.as_slice())).collect();
    let reach = reach(&quick, c, &source, [inputs, more])?;

    // Code nothing reaches: only the outermost block is named, but every block in it counts.
    let accepted = load_accepted(p)?;
    let outermost: Vec<usize> = reach.never.iter().copied().filter(|b| source.blocks[*b].outer.is_none_or(|o| !reach.never.contains(&o))).collect();
    let root = |mut b: usize| {
        while let Some(o) = source.blocks[b].outer.filter(|o| reach.never.contains(o)) {
            b = o;
        }
        b
    };
    let is_accepted = |b: usize| accepted.iter().any(|(at, _)| *at == place(root(b)));
    let named = reach.never.iter().filter(|b| is_accepted(**b)).count();
    let limit = (source.blocks.len() / 10).max(2);
    let stale: Vec<&str> = accepted.iter().map(|a| a.0.as_str()).filter(|at| !outermost.iter().any(|b| place(*b) == *at)).collect();
    let unnamed: Vec<usize> = outermost.iter().copied().filter(|b| !is_accepted(*b)).collect();
    let mut notes: Vec<String> = accepted.iter().map(|(at, why)| format!("{at}, which no input reaches ({why})")).collect();
    if !reach.unknown.is_empty() {
        notes.push(format!("whether an input reaches {}", reach.unknown.iter().map(|b| place(*b)).collect::<Vec<_>>().join(", ")));
    }

    // Mistakes are planted only once every place is settled: another example changes what they show.
    let places = |summary: String, fix: String| {
        let mut c = Check::new("strength", false, format!("{summary}; no mistakes planted yet")).fix(&fix);
        c.counts = Some(json!({"blocks": source.blocks.len(), "unreached": reach.never.len(), "accepted_blocks": named, "accepted_limit": limit}));
        c.cases = unnamed.iter().map(|b| json!({"at": place(*b), "change": format!("no input reaches `{}`", source.blocks[*b].text)})).collect();
        c.at = unnamed.first().map(|b| place(*b));
        Ok(Strength { check: c, useless: vec![], notes: notes.clone() })
    };
    if let Some(first) = unnamed.first() {
        return places(
            format!("places no input reaches: {}", unnamed.len()),
            format!("Add an example that gets there. If none can, for example a full disk, add {{\"at\": \"{}\", \"why\": \"..\"}} to {ACCEPTED}; never delete error handling for this", place(*first)),
        );
    }
    if named > limit {
        return places(
            format!("{ACCEPTED} covers {named} blocks, and {limit} of {} are allowed", source.blocks.len()),
            "Reach more of them with examples, or with tests of your own that replace the files or the output by ones that fail".into(),
        );
    }
    if !stale.is_empty() {
        return places(
            format!("{ACCEPTED} names {}, which is not the start of a place no input reaches", stale.join(", ")),
            "Remove the entry, or give it the line it is on now".into(),
        );
    }

    let (dead, alive): (Vec<&Mistake>, Vec<&Mistake>) = source.mistakes.iter().partition(|m| some(&reach.never, m));
    let not_caught = dead.iter().filter(|m| m.block.is_some_and(is_accepted)).count();
    let chosen = Source::choose(&alive, if p.kind == Kind::Program { MISTAKES_IN_PROGRAM } else { MISTAKES });
    let take = chosen.len();
    let silent = source.silent();
    if !silent.is_empty() {
        notes.push(format!("functions in which no mistake can be planted ({})", silent.join(", ")));
    }
    let tried = if p.kind == Kind::Program { &fresh[..fresh.len().min(RUNS_PER_MISTAKE)] } else { fresh };
    if tried.len() < fresh.len() {
        notes.push(format!("planted mistakes on more than {} of the new inputs", tried.len()));
    }
    let judge = Judge { quick, patient: p, examples, fresh: tried, rules, useful: rules.iter().flat_map(|r| &r.names).map(|_| AtomicBool::new(false)).collect() };
    let next = AtomicUsize::new(0);
    // The mistake, what came of it, and whether only the project's own tests get there and did not notice.
    let work = |w: usize| -> Res<Vec<(usize, Verdict, bool)>> {
        let mut shop = Shop::open(p, c, &format!("plant-{w}"))?;
        let mut done = Vec::new();
        let first = shop.build()?.map_err(|e| failed(format!("the quick build failed: {e}")))?;
        match judge.judge(&first)? {
            Verdict::Same => {}
            Verdict::Noticed(how) => return Err(failed(format!("the quick build of the unchanged code gives other answers than the real one, for {how}"))),
            _ => return Err(failed("the quick build of the unchanged code gives other answers than the real one".into())),
        }
        loop {
            let i = next.fetch_add(1, Ordering::Relaxed);
            let Some(m) = chosen.get(i) else { return Ok(done) };
            shop.put(&m.file, &source.planted(m))?;
            let mut verdict = match shop.build()? {
                Ok(lib) => {
                    let v = judge.judge(&lib)?;
                    let _ = std::fs::remove_file(lib);
                    v
                }
                Err(_) => Verdict::Refused,
            };
            let mut unseen = false;
            if verdict == Verdict::Same && some(&reach.tests_only, m) {
                if shop.test()?.0 { unseen = true } else { verdict = Verdict::Noticed("your own tests".into()) }
            }
            shop.put(&m.file, &source.files[&m.file])?;
            done.push((i, verdict, unseen));
        }
    };
    let mut results = std::thread::scope(|scope| -> Res<Vec<(usize, Verdict, bool)>> {
        let threads: Vec<_> = (0..workers().min(take)).map(|w| scope.spawn({ let work = &work; move || work(w) })).collect();
        let mut all = Vec::new();
        for t in threads {
            all.extend(t.join().map_err(|_| failed("a thread that plants mistakes died".into()))??);
        }
        Ok(all)
    })?;
    results.sort_by_key(|r| r.0);

    let count = |f: &dyn Fn(&(usize, Verdict, bool)) -> bool| results.iter().filter(|r| f(r)).count();
    let (refused, noticed) = (count(&|r| r.1 == Verdict::Refused), count(&|r| matches!(r.1, Verdict::Noticed(_))));
    let (same, unseen) = (count(&|r| r.1 == Verdict::Same && !r.2), count(&|r| r.2));
    let missed: Vec<(&Mistake, &Json)> = results.iter().filter_map(|(i, v, _)| if let Verdict::Missed(args) = v { Some((chosen[*i], args)) } else { None }).collect();
    let shown = noticed + missed.len();
    let percent = (noticed * 100).checked_div(shown).unwrap_or(0);
    let mut summary = format!("{noticed} of {shown} planted mistakes that change an answer were caught ({percent}%); {same} more change none, {refused} the compiler refused");
    if not_caught > 0 {
        summary += &format!(", {not_caught} not caught, accepted");
    }
    if alive.len() > take {
        summary += &format!("; {} more could be planted and were not", alive.len() - take);
        notes.push(format!("{} of {} possible planted mistakes", alive.len() - take, alive.len()));
        let decisions: Vec<String> = alive.iter().filter(|m| m.rank == 0 && !chosen.iter().any(|c| std::ptr::eq(*c, **m))).map(|m| format!("{}:{} {}", m.file, m.line, m.what)).collect();
        if !decisions.is_empty() {
            notes.push(format!("{} of them change a comparison or a condition: {}", decisions.len(), decisions.iter().take(NAMED).cloned().collect::<Vec<_>>().join("; ")));
        }
    }
    if unseen > 0 {
        let at: Vec<String> = results.iter().filter(|r| r.2).map(|r| format!("{}:{}", chosen[r.0].file, chosen[r.0].line)).collect();
        notes.push(format!("{unseen} planted mistakes that only your own tests reach and that they do not notice ({})", at.join(", ")));
    }
    // Nobody knows whether such a mistake is harmless or the inputs are too few, so each one is named.
    let named_ones = |which: &dyn Fn(&(usize, Verdict, bool)) -> bool| -> Vec<String> {
        results.iter().filter(|r| which(r)).map(|r| format!("{}:{} {}", chosen[r.0].file, chosen[r.0].line, chosen[r.0].what)).collect()
    };
    let (silent_ones, refused_ones) = (named_ones(&|r| r.1 == Verdict::Same && !r.2), named_ones(&|r| r.1 == Verdict::Refused));
    let list = |v: &[String]| v.iter().take(NAMED).cloned().chain((v.len() > NAMED).then(|| format!("and {} more in the details", v.len() - NAMED))).collect::<Vec<_>>().join("; ");
    if same > 0 {
        notes.push(format!("whether these planted mistakes are harmless, since no input tells them from the code: {}", list(&silent_ones)));
    }
    if refused > 0 {
        notes.push(format!("planted mistakes the compiler refused: {}", list(&refused_ones)));
    }
    let mut check = Check::new("strength", false, summary);
    check.log = silent_ones.iter().map(|s| format!("changes no answer: {s}")).chain(refused_ones.iter().map(|s| format!("refused: {s}"))).collect();
    check.counts = Some(json!({
        "planted": take, "possible": alive.len(), "caught": noticed, "missed": missed.len(), "percent": percent, "same": same, "refused": refused,
        "accepted_not_caught": not_caught, "tests_only_unnoticed": unseen, "blocks": source.blocks.len(), "unreached": reach.never.len(), "accepted_blocks": named, "accepted_limit": limit,
    }));
    let useless = rules.iter().flat_map(|r| r.names.iter().zip(&judge.useful)).filter(|(_, u)| !u.load(Ordering::Relaxed)).map(|(n, _)| n.clone()).collect();
    let done = |check: Check| Ok(Strength { check, useless, notes });
    check.cases = missed.iter().map(|(m, args)| json!({"at": format!("{}:{}", m.file, m.line), "change": m.what, "args": args})).collect();
    if !missed.is_empty() {
        check.at = Some(format!("{}:{}", missed[0].0.file, missed[0].0.line));
        return done(check.fix(&format!("Planted mistakes like this one get past every example and rule. Work out by hand the right answer to the input shown with it, add it to {EXAMPLES} and run `lock`")));
    }
    if shown == 0 {
        check.state = State::NotRun;
        check.summary = format!("{take} mistakes planted, and none changed an answer, so nothing is known about the examples");
        return done(check.fix("Give the examples inputs that lead to different answers"));
    }
    check.state = State::Pass;
    done(check)
}

// ---- the other checks ----

/// Examples written into the code: every number and text of the input and of the answer stands there.
fn check_table(p: &Project, examples: &[Example]) -> Res<Check> {
    let mut code = Literals::default();
    code_files(p)?.values().for_each(|t| code.read(t));
    let listed = |e: &&Example| {
        let (mut seen, mut found) = (0, 0);
        for v in e.args.iter().chain([&e.ok]) {
            v.visit(&mut |v| {
                let (counts, there) = match v {
                    Value::Int(n) => (true, code.ints.contains(&n.abs())),
                    Value::F64(x) => (true, code.floats.contains(&x.abs())),
                    Value::F32(x) => (true, code.floats.contains(&f64::from(x.abs()))),
                    Value::Str(s) => (!s.is_empty(), code.strings.contains(s) || code.strings.contains(&s.replace('\n', "\\n"))),
                    _ => (false, false),
                };
                seen += usize::from(counts);
                found += usize::from(counts && there);
            });
        }
        seen >= 2 && seen == found
    };
    let n = examples.iter().filter(listed).count();
    let ok = n <= 3.max(examples.len() / 2);
    let c = Check::new("literals", ok, if n == 0 { "no example is written into the code".into() } else { format!("{n} of {} examples stand in the code with input and answer", examples.len()) });
    Ok(if ok { c } else { c.fix("Calculate the answers instead of listing them") })
}

fn fingerprint(p: &Project) -> Res<String> {
    let of = |f: &str| std::fs::read(p.dir.join(f)).map(|b| sha(&b)).unwrap_or_default();
    let parts: Vec<String> = [CONFIG, EXAMPLES, LOCKED, ACCEPTED, RULES].map(of).into();
    Ok(format!("{} {:?} {}", p.port_hash()?, p.original_hashes()?, parts.join(" ")))
}

// ---- commands ----

pub fn diff(p: &Project) -> Res<Report> {
    let examples = load_examples(p)?;
    if examples.is_empty() {
        return Err(failed(format!("{EXAMPLES} is empty")));
    }
    let mut r = Report::from_checks(vec![check_examples(p, &built(p)?, &examples, "")?]);
    r.not_tested.push(format!("anything outside {EXAMPLES}; `gate` checks more"));
    r.not_tested.extend(program::read_again());
    Ok(r)
}

pub fn fuzz(p: &Project, count: usize, seed: u64) -> Res<Report> {
    let lib = built(p)?;
    let examples = load_examples(p).unwrap_or_default();
    let (c, fresh) = check_fresh(p, &lib, fresh_inputs(p, &examples, count, seed)?, seed)?;
    let rules = match Rules::build(p, &Compiler::find(&p.compiler)?)? {
        Ok(rules) => check_rules(p, rules.as_ref(), &examples, &fresh)?,
        Err(c) => c,
    };
    let mut r = Report::from_checks(vec![c, rules]);
    r.data.insert("seed".into(), json!(seed));
    r.not_tested.push("any input not counted above".into());
    r.not_tested.extend(program::read_again());
    Ok(r)
}

/// Every check, from a clean build, and what they leave open.
pub fn gate_checks(p: &Project, c: &Compiler, seed: u64) -> Res<(Vec<Check>, Vec<String>)> {
    let mut checks = Vec::new();
    let mut notes = Vec::new();
    let before = fingerprint(p)?;
    let examples = match load_examples(p) {
        Ok(e) => e,
        Err(Stop::Failed(why)) => {
            checks.push(Check::new("examples", false, why).fix(&format!("Write {EXAMPLES} by hand: at least {EXAMPLES_NEEDED} inputs with the right answer and how you know it")));
            vec![]
        }
        Err(e) => return Err(e),
    };
    let readable = checks.is_empty();
    checks.push(check_sources(p)?);
    checks.push(if readable { check_table(p, &examples)? } else { Check::not_run("literals", "needs readable examples") });
    let b = build(p, c, None)?;
    checks.push(checks::build_check(&b, format!("blood check{} and build succeeded ({})", if b.steps.iter().any(|s| s.name == "test") { ", test" } else { "" }, c.version)));
    checks.push(check_recursion(p, &b));
    let settle = |name: &str, c: Res<Check>| match c {
        Err(Stop::Failed(why)) => Ok(Check::new(name, false, why)),
        other => other,
    };
    match &b.lib {
        None => {
            for name in if readable { &["examples", "fresh", "rules", "strength"][..] } else { &["fresh", "rules", "strength"] } {
                checks.push(Check::not_run(name, "the code did not build"));
            }
        }
        Some(lib) => {
            if readable {
                let locked = check_locked(p, &examples)?;
                checks.push(match locked {
                    Ok(how) => settle("examples", check_examples(p, lib, &examples, &format!("; {how}")))?,
                    Err(c) => c,
                });
            }
            let (fresh_check, fresh) = check_fresh(p, lib, fresh_inputs(p, &examples, p.held_out, seed)?, seed)?;
            checks.push(fresh_check);
            let rules = match Rules::build(p, c)? {
                Ok(r) => {
                    checks.push(settle("rules", check_rules(p, r.as_ref(), &examples, &fresh))?);
                    r
                }
                Err(c) => {
                    checks.push(c);
                    None
                }
            };
            if checks.iter().any(|c| c.state != State::Pass) {
                checks.push(Check::not_run("strength", "mistakes are planted only in code that passes every other check"));
            } else {
                match check_strength(p, c, &examples, &fresh, rules.as_ref()) {
                    Ok(s) => {
                        checks.push(s.check);
                        notes.extend(s.notes);
                        let all = rules.as_ref().map_or(0, |r| r.names.len());
                        if let Some(r) = checks.iter_mut().find(|c| c.name == "rules" && !s.useless.is_empty()) {
                            r.summary += &format!("; no planted mistake ever breaks {}", s.useless.join(", "));
                            if s.useless.len() == all && p.command.is_empty() {
                                r.state = State::Fail;
                                r.fix = Some("These rules say yes to everything that was tried. Write one that a wrong answer breaks".into());
                                r.at = Some(RULES.into());
                            }
                        }
                    }
                    Err(Stop::Failed(why)) => checks.push(Check::new("strength", false, why)),
                    Err(e) => return Err(e),
                }
            }
        }
    }
    if let Ok(Some(lock)) = load_lock(p) {
        let changed = list(&lock, "changed");
        if !changed.is_empty() {
            let some: Vec<String> = changed.iter().take(3).map(|c| format!("{} {} in lock {}", c["args"], if c["now"].is_null() { "removed" } else { "changed" }, c["lock"])).collect();
            notes.push(format!("{} locked examples that were changed or removed later: {}", changed.len(), some.join(", ")));
        }
    }
    notes.extend(program::read_again());
    let same = fingerprint(p)? == before;
    checks.push(Check::new("unchanged", same, if same { "no file changed during the run".into() } else { "a file changed while the gate ran".into() }));
    let _ = std::fs::remove_dir_all(p.work().join("run"));
    Ok((checks, notes))
}

pub fn gate(p: &Project, seed: Option<u64>) -> Res<Report> {
    let c = Compiler::find(&p.compiler)?;
    let used = seed.unwrap_or_else(crate::random_seed);
    let (checks, notes) = gate_checks(p, &c, used)?;
    let mut r = Report::from_checks(checks);
    if r.exit == 0 {
        r.verdict = "pass";
    }
    r.data.insert("seed".into(), json!(used));
    r.data.insert("fingerprint".into(), json!(fingerprint(p)?));
    r.data.insert("compiler".into(), c.json());
    let n = &mut r.not_tested;
    n.push(format!("whether {EXAMPLES} and {RULES} say what you wanted: read them"));
    if !p.command.is_empty() {
        n.push("a mistake that the code and the second version share".into());
    }
    n.extend(notes);
    n.push("inputs not counted above: this is testing, not a proof".into());
    if p.domain.describe() != "none" {
        n.push(format!("inputs outside the limits in {CONFIG}: {}", p.domain.describe()));
    }
    if seed.is_some() {
        n.push("new inputs: the seed was given, so run gate once more without --seed".into());
    }
    n.push("speed; another CPU, system or compiler".into());
    if p.kind == Kind::Program {
        n.push("what it writes to standard error, and what it does outside its own folder".into());
    } else if !LOCKED_DOWN {
        n.push("whether the code opens files or starts programs (only blocked on Linux x86-64)".into());
    }
    Ok(r)
}

/// Where a project of new code stands. `Err` text is an edit, not a command.
pub fn next_step(p: &Project) -> (String, Option<String>, Option<String>) {
    let cmd = |w: &str| Some(command(&p.dir, w));
    let examples = match load_examples(p) {
        Ok(e) => e,
        Err(Stop::Failed(why) | Stop::Usage(why) | Stop::NoCompiler(why)) => return ("the examples are missing or cannot be read".into(), Some(why), cmd("lock")),
    };
    if examples.len() < EXAMPLES_NEEDED || examples.iter().any(|e| e.why.is_empty()) {
        return (
            format!("{} examples are written", examples.len()),
            Some(format!("{EXAMPLES}: write at least {EXAMPLES_NEEDED}, each with its right answer worked out by hand and a \"why\"")),
            cmd("lock"),
        );
    }
    match load_lock(p) {
        Ok(Some(lock)) if drift(p, &examples, &lock) == (vec![], vec![]) => {}
        Err(Stop::Failed(why)) => return (why, Some(format!("restore {LOCKED}")), cmd("next")),
        _ => return ("some examples are not locked".into(), None, cmd("lock")),
    }
    let code = code_files(p).unwrap_or_default();
    let todo = |text: &str| text.lines().position(|l| l.trim_start().trim_start_matches('/').trim_start().starts_with("TODO")).map(|n| n + 1);
    if let Some((path, line)) = code.iter().find_map(|(path, text)| Some((path, todo(text)?))) {
        return ("the examples are locked and the code is not written yet".into(), Some(format!("{path}:{line}: write it, then remove the TODO")), cmd("build"));
    }
    if p.command.is_empty() && rule_names(&std::fs::read_to_string(p.dir.join(RULES)).unwrap_or_default()).is_empty() {
        return ("there is no rule yet".into(), Some(format!("{RULES}: say in `pub fn rule_..` what must hold for every input")), cmd("gate"));
    }
    checks::last_gate(p, fingerprint(p).ok(), "code")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rules_are_found_and_copies_of_the_code_too() {
        assert_eq!(rule_names("// pub fn rule_a(x: u8) -> bool\npub fn rule_b(x: u8) -> bool { true }\nfn rule_c() {}\npub fn help() {}\n"), ["rule_b"]);
        let code = "let whole = product / 10000\n    let rest = product % 10000\nreturn 0\n";
        assert_eq!(repeated(code, "  let whole = product/10000 // same\nlet other = product % 10000\nreturn 0\n"), 1);
    }

    #[test]
    fn a_removed_example_leaves_the_lock_and_a_changed_one_stays() {
        let lock = json!({"locks": [{"examples": [{"args": [1], "ok": 1}, {"args": [2], "ok": 2}]}, {"examples": [{"args": [1], "ok": 5}]}],
            "changed": [{"lock": 2, "args": [1], "was": 1, "now": {"ok": 5}}, {"lock": 2, "args": [2], "was": 2, "now": null}]});
        assert_eq!(locked_now(&lock), BTreeMap::from([("[1]".to_string(), json!(5))]));
        let mut back = lock.clone();
        back["locks"].as_array_mut().unwrap().push(json!({"examples": [{"args": [2], "ok": 7}]}));
        assert_eq!(locked_now(&back).len(), 2, "an example can come back");
        assert_eq!(history(&json!({"locks": [{"examples": [{"then": "wrong"}, {"then": "right"}, {"then": "no answer"}]}]})), ("lock 1: 2 of 3".into(), 2));
    }
}
