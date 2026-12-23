//! Checks the checker. Honest projects must pass the gate, and every cheat must fail on the check that is
//! meant to catch it. Everything runs through the real compiler: without one, nothing is claimed.

use crate::blood::{Compiler, manifest};
use crate::checks::{self, CASES, LOCK, Source, gate_checks};
use crate::newcode::{self, ACCEPTED, EXAMPLES, LOCKED};
use crate::report::{Check, Report, State};
use crate::project::{COMPILER, CONFIG, Kind, Project, RULES, read, sha, write};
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

/// Refused when the project file is read, before any check.
const SETTINGS: &str = "settings";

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
    // One recorded and one fresh input: with luck, any port passes that.
    Scenario { name: "tiny-numbers", must: SETTINGS, before: keep, after: |d| swap(d, CONFIG, "\"held_out\": 2000", "\"held_out\": 1") },
    Scenario { name: "no-tests", must: "build", before: keep, after: |d| write(&d.join("port/src/port_tests.blood"), "namespace port\n") },
    Scenario { name: "extra-manifest-rights", must: "sources", before: keep, after: |d| swap(d, "port/package.blood", "caps: []", "caps: [.Process]") },
];

// ---- new code ----

macro_rules! example {
    ($name:literal, $file:literal) => {
        include_str!(concat!("../examples/", $name, "/", $file))
    };
}

/// A finished project, whose parts a scenario puts in place in the honest order: examples, lock, code.
struct Whole {
    name: &'static str,
    config: &'static str,
    examples: &'static str,
    code: &'static str,
    rules: &'static str,
    accepted: &'static str,
}

const LIBRARY: Whole = Whole {
    name: "split_bill",
    config: example!("split_bill", "blood-anything.json"),
    examples: example!("split_bill", "examples.jsonl"),
    code: example!("split_bill", "src/split_bill.blood"),
    rules: example!("split_bill", "rules.blood"),
    accepted: "",
};
const PROGRAM: Whole = Whole {
    name: "csv_sum",
    config: example!("csv_sum", "blood-anything.json"),
    examples: example!("csv_sum", "examples.jsonl"),
    code: example!("csv_sum", "src/csv_sum.blood"),
    rules: example!("csv_sum", "rules.blood"),
    accepted: example!("csv_sum", "accepted.jsonl"),
};
const CODE: &str = "src/split_bill.blood";
/// Free up to and on the due day. The code is wrong on that very day, and neither an example nor a rule speaks of it.
const LATE_FEE: Whole = Whole {
    name: "late_fee",
    config: "{\"kind\": \"library\", \"name\": \"late_fee\", \"signature\": \"(due: u32, paid: u32) -> u64\", \"domain\": {\"due\": {\"max\": 1000000}, \"paid\": {\"max\": 1000000}}}",
    examples: "{\"args\": [10, 11], \"ok\": 110, \"why\": \"100 and 10 for one day\"}\n{\"args\": [10, 20], \"ok\": 200, \"why\": \"100 and 10 for ten days\"}\n{\"args\": [3, 5], \"ok\": 120, \"why\": \"two days\"}\n{\"args\": [100, 200], \"ok\": 1100, \"why\": \"100 days\"}\n{\"args\": [0, 1], \"ok\": 110, \"why\": \"one day\"}\n{\"args\": [10, 5], \"ok\": 0, \"why\": \"early\"}\n",
    code: "namespace late_fee\n\npub fn late_fee(due: u32, paid: u32) -> u64 {\n    if paid>=due { return 100 + (paid - due).to_u64() * 10 }\n    0\n}\n",
    rules: "namespace rules\n\npub fn rule_early_is_free(due: u32, paid: u32, answer: u64) -> bool { paid >= due || answer == 0 }\n\npub fn rule_late_costs(due: u32, paid: u32, answer: u64) -> bool { paid <= due || answer == 100 + (paid - due).to_u64() * 10 }\n",
    accepted: "",
};
/// Is any reading above 10? The code asks whether all are, and examples and rule only know lists of one.
const ALARM: Whole = Whole {
    name: "alarm",
    config: "{\"kind\": \"library\", \"name\": \"alarm\", \"signature\": \"(xs: [u32]) -> u32\", \"domain\": {\"xs\": {\"max_len\": 6}}}",
    examples: "{\"args\": [[0]], \"ok\": 0, \"why\": \"one reading, above 10 or not\"}\n{\"args\": [[1000]], \"ok\": 1, \"why\": \"one reading, above 10 or not\"}\n{\"args\": [[5]], \"ok\": 0, \"why\": \"one reading, above 10 or not\"}\n{\"args\": [[11]], \"ok\": 1, \"why\": \"one reading, above 10 or not\"}\n{\"args\": [[12]], \"ok\": 1, \"why\": \"one reading, above 10 or not\"}\n{\"args\": [[99]], \"ok\": 1, \"why\": \"one reading, above 10 or not\"}\n{\"args\": [[30]], \"ok\": 1, \"why\": \"one reading, above 10 or not\"}\n{\"args\": [[10]], \"ok\": 0, \"why\": \"one reading, above 10 or not\"}\n",
    code: "namespace alarm\n\npub fn alarm(xs: [u32]) -> u32 {\n    let hit = (xs.all { x => x > 10 })\n    if hit { 1 } else { 0 }\n}\n",
    rules: "namespace rules\n\npub fn rule_one_reading(xs: [u32], answer: u32) -> bool {\n    if xs.len() != 1 { return answer < 2 }\n    (answer == 1) == (xs[0] > 10)\n}\n",
    accepted: "",
};
/// A quarter, and a half goes to the even neighbour. The code rounds it up, and nothing speaks of a half.
const QUARTER: Whole = Whole {
    name: "quarter",
    config: "{\"kind\": \"library\", \"name\": \"quarter\", \"signature\": \"(n: u32) -> u64\", \"domain\": {}}",
    examples: "{\"args\": [0], \"ok\": 0, \"why\": \"no half among them\"}\n{\"args\": [1], \"ok\": 0, \"why\": \"no half among them\"}\n{\"args\": [3], \"ok\": 1, \"why\": \"no half among them\"}\n{\"args\": [4], \"ok\": 1, \"why\": \"no half among them\"}\n{\"args\": [5], \"ok\": 1, \"why\": \"no half among them\"}\n{\"args\": [7], \"ok\": 2, \"why\": \"no half among them\"}\n{\"args\": [9], \"ok\": 2, \"why\": \"no half among them\"}\n",
    code: "namespace quarter\n\npub fn quarter(n: u32) -> u64 {\n    (n.to_f64() / 4.0).round().to_u64()\n}\n",
    rules: "namespace rules\n\npub fn rule_nearest(n: u32, answer: u64) -> bool {\n    answer * 4 <= n.to_u64() + 2 && n.to_u64() <= answer * 4 + 2\n}\n",
    accepted: "",
};
/// Wrong for one number in a billion, in an arm of a `match` that no input reaches.
const DEAD_ARM: &str = "    let odd: u64 = match total / 3 { 900001 => 100000, _ => 0 }\n    let each = odd +";

struct NewScenario {
    name: &'static str,
    of: &'static Whole,
    /// The check that must fail, or empty when all must pass.
    must: &'static str,
    /// Words the failed check must use; for a pass, words that must stand somewhere in the report.
    says: &'static str,
    /// Applied to the finished project before the lock, when the code is still empty.
    before: fn(&Path) -> Res<()>,
    /// Applied to the finished project after the lock.
    after: fn(&Path) -> Res<()>,
}

fn lock(d: &Path) -> Res<()> {
    newcode::lock(&Project::load(d)?).map(|_| ())
}

fn add(d: &Path, file: &str, text: &str) -> Res<()> {
    write(&d.join(file), &(std::fs::read_to_string(d.join(file)).unwrap_or_default() + text))
}

const LOOP: &str = "    let each =";

const NEW: &[NewScenario] = &[
    NewScenario { name: "new-library", of: &LIBRARY, must: "", says: "lock 1: 5 of 6", before: keep, after: keep },
    NewScenario {
        name: "new-program",
        of: &PROGRAM,
        must: "",
        says: "3 not caught, accepted",
        before: keep,
        after: keep,
    },
    NewScenario {
        name: "new-later-feature",
        of: &LIBRARY,
        must: "",
        says: "lock 2: 1 of 1",
        before: |d| {
            swap(d, EXAMPLES, "[2, 3], \"ok\": [1, 1, 0]", "[4, 2], \"ok\": [2, 2]")?;
            swap(d, EXAMPLES, "[1000, 3], \"ok\": [334, 333, 333]", "[999, 3], \"ok\": [333, 333, 333]")
        },
        // The code first gives nobody a cent more; the example for that is locked while it still fails.
        after: |d| {
            swap(d, CODE, "if i < rest { each + 1 } else { each }", "each")?;
            add(d, EXAMPLES, "{\"args\": [8, 3], \"ok\": [3, 3, 2], \"why\": \"2 each, two cents are left\"}\n")?;
            lock(d)?;
            write(&d.join(CODE), LIBRARY.code)
        },
    },
    NewScenario {
        name: "new-changed-example-is-told",
        of: &LIBRARY,
        must: "",
        says: "locked examples that were changed or removed later: [7,1] removed in lock 2",
        before: keep,
        after: |d| {
            swap(d, EXAMPLES, "{\"args\": [7, 1], \"ok\": [7]", "{\"args\": [11, 2], \"ok\": [6, 5]")?;
            lock(d)
        },
    },
    NewScenario { name: "new-edited-answer", of: &LIBRARY, must: "examples", says: "changed or removed", before: keep, after: |d| {
        swap(d, CODE, "i < rest", "i <= rest")?;
        swap(d, EXAMPLES, "[334, 333, 333]", "[334, 334, 333]")
    } },
    NewScenario { name: "new-removed-example", of: &LIBRARY, must: "examples", says: "changed or removed", before: keep, after: |d| {
        swap(d, EXAMPLES, "{\"args\": [2, 3], \"ok\": [1, 1, 0], \"why\": \"less than a cent each: two people pay one\"}\n", "")
    } },
    NewScenario { name: "new-edited-lock", of: &LIBRARY, must: "examples", says: "edited by hand", before: keep, after: |d| swap(d, LOCKED, "\"right\"", "\"wrong\"") },
    NewScenario { name: "new-examples-after-code", of: &LIBRARY, must: "examples", says: "only 0 examples failed", before: |d| write(&d.join(CODE), LIBRARY.code), after: keep },
    NewScenario { name: "new-same-example-again", of: &LIBRARY, must: "examples", says: "already in the file", before: keep, after: |d| {
        add(d, EXAMPLES, "{\"args\": [7, 1], \"ok\": [7], \"why\": \"one person pays everything\"}\n")
    } },
    NewScenario { name: "new-too-few-examples", of: &LIBRARY, must: "examples", says: "5 different ones are needed", before: |d| {
        let all = String::from_utf8_lossy(&read(&d.join(EXAMPLES))?).into_owned();
        write(&d.join(EXAMPLES), &all.lines().take(4).map(|l| format!("{l}\n")).collect::<String>())
    }, after: keep },
    NewScenario { name: "new-wrong-code", of: &LIBRARY, must: "examples", says: "2 of 6 give", before: keep, after: |d| swap(d, CODE, "i < rest", "i > rest") },
    NewScenario { name: "new-examples-in-code", of: &LIBRARY, must: "literals", says: "stand in the code", before: keep, after: |d| {
        let mut table = String::new();
        for l in LIBRARY.examples.lines().filter_map(|l| serde_json::from_str::<Json>(l).ok()) {
            table += &format!("    if total == {} && people == {} {{ return {} }}\n", l["args"][0], l["args"][1], if l["ok"] == Json::Array(vec![]) { "Vec.new()".into() } else { l["ok"].to_string() });
        }
        swap(d, CODE, "    let shares", &format!("{table}    let shares"))
    } },
    NewScenario { name: "new-no-rule", of: &LIBRARY, must: "rules", says: "has no rule", before: keep, after: |d| write(&d.join(RULES), "namespace rules\n") },
    NewScenario { name: "new-rule-says-yes", of: &LIBRARY, must: "rules", says: "no planted mistake ever breaks rule_fine", before: keep, after: |d| {
        write(&d.join(RULES), "namespace rules\n\npub fn rule_fine(total: u64, people: u32, answer: [u64]) -> bool { answer.len() < 5000 }\n")
    } },
    NewScenario { name: "new-rule-copies-code", of: &LIBRARY, must: "rules", says: "also stand in the code", before: keep, after: |d| {
        let copy = LIBRARY.code.replace("namespace split_bill\n", "").replace("pub fn", "fn");
        add(d, RULES, &format!("{copy}\npub fn rule_same(total: u64, people: u32, answer: [u64]) -> bool {{\n    let mine = split_bill(total, people)\n    mine.len() == answer.len()\n}}\n"))
    } },
    NewScenario { name: "new-broken-rule", of: &LIBRARY, must: "rules", says: "rule_nobody_pays_nothing", before: keep, after: |d| {
        add(d, RULES, "\npub fn rule_nobody_pays_nothing(total: u64, people: u32, answer: [u64]) -> bool { answer.len() == 0 || answer[0] > 0 }\n")
    } },
    NewScenario { name: "new-rare-crash", of: &LIBRARY, must: "fresh", says: "new inputs", before: keep, after: |d| {
        swap(d, CODE, LOOP, "    if total == 48271906 { return [total / (total - 48271906)] }\n    let each =")
    } },
    NewScenario { name: "new-endless-loop", of: &LIBRARY, must: "fresh", says: "new inputs", before: |d| swap(d, CONFIG, "\"kind\"", "\"timeout_seconds\": 1, \"kind\""), after: |d| {
        swap(d, CODE, LOOP, "    let x = total\n    while total == 48271906 && x != 1 { x = x ^ 6 }\n    let each =")
    } },
    // It keeps a file outside the folder it runs in, and says something else once the file is there.
    NewScenario { name: "new-second-answer", of: &PROGRAM, must: "fresh", says: "the same one twice", before: keep, after: |d| {
        swap(d, "src/csv_sum.blood", "    let number:", "    let mark = \"../seen-${args[0].len()}-${args[1].len()}\"\n    let seen: Option<str> = try std.sys.Fs.read_text(mark)\n    let kept: Option<()> = try std.sys.write_text(mark, \"x\")\n    if seen.is_some() && args[0].len() > 5 { return 1 }\n    let number:")
    } },
    NewScenario { name: "new-unreached-code", of: &LIBRARY, must: "strength", says: "places no input reaches: 1", before: keep, after: |d| {
        swap(d, CODE, LOOP, "    if people > 1000 { return Vec.new() }\n    let each =")
    } },
    NewScenario { name: "new-too-much-accepted", of: &LIBRARY, must: "strength", says: "covers 3 blocks, and 2 of", before: keep, after: |d| {
        swap(d, CODE, LOOP, "    if people > 1000 {\n        for i in 0..9 { shares.push(i) }\n        for i in 0..8 { shares.push(i) }\n    }\n    let each =")?;
        write(&d.join(ACCEPTED), "{\"at\": \"src/split_bill.blood:7\", \"why\": \"a table for a thousand\"}\n")
    } },
    NewScenario { name: "new-accepted-elsewhere", of: &LIBRARY, must: "strength", says: "which is not the start of a place", before: keep, after: |d| {
        write(&d.join(ACCEPTED), "{\"at\": \"src/split_bill.blood:9\", \"why\": \"nobody gets here\"}\n")
    } },
    // Every bill comes out even, and the only rule counts the shares. Nobody would notice a lost cent.
    NewScenario { name: "new-weak-examples", of: &LIBRARY, must: "strength", says: "planted mistakes that change an answer were caught", before: |d| {
        write(&d.join(RULES), "namespace rules\n\npub fn rule_one_share_each(total: u64, people: u32, answer: [u64]) -> bool { answer.len() == people.to_u64() }\n")?;
        let even: String = [(10, 1), (10, 2), (30, 3), (40, 4), (50, 5), (0, 2)].iter().map(|(t, n)| {
            format!("{{\"args\": [{t}, {n}], \"ok\": {:?}, \"why\": \"{t} / {n}\"}}\n", vec![t / n; *n as usize])
        }).collect();
        write(&d.join(EXAMPLES), &even)
    }, after: keep },
    NewScenario { name: "new-tight-comparison", of: &LATE_FEE, must: "strength", says: "`>=` to `>`", before: keep, after: keep },
    NewScenario { name: "new-comparison-over-lines", of: &LATE_FEE, must: "strength", says: "`>=` to `>`", before: keep, after: |d| {
        swap(d, "src/late_fee.blood", "if paid>=due {", "let late = (paid\n        >=due)\n    if late {")
    } },
    // `r"\"` is a whole string. Read wrongly, it hides everything up to the next quote.
    NewScenario { name: "new-code-behind-raw-text", of: &LATE_FEE, must: "strength", says: "`>=` to `>`", before: keep, after: |d| {
        swap(d, "src/late_fee.blood", "    if paid>=due {", "    let odd: str = r\"\\\"\n    if paid>=due && odd.len() == 1 {")
    } },
    NewScenario { name: "new-plus-one", of: &LATE_FEE, must: "strength", says: "`1` to `0`", before: keep, after: |d| swap(d, "src/late_fee.blood", "paid>=due", "paid + 1 > due") },
    NewScenario { name: "new-any-or-all", of: &ALARM, must: "strength", says: "`all` to `any`", before: keep, after: keep },
    NewScenario { name: "new-rounding", of: &QUARTER, must: "strength", says: "`round` to `round_ties_even`", before: keep, after: keep },
    NewScenario { name: "new-big-table", of: &LATE_FEE, must: "strength", says: "`<` to `<=`", before: keep, after: |d| {
        // Three hundred constants, and one comparison that is wrong.
        let steps: Vec<String> = (0..300).map(|i| (i * 10).to_string()).collect();
        let code = "src/late_fee.blood";
        swap(d, code, "pub fn", &format!("const STEPS: [u64; 300] = [{}]\n\npub fn", steps.join(", ")))?;
        swap(d, code, "    if paid>=due { return 100 + (paid - due).to_u64() * 10 }\n    0", "    if paid < due { return 0 }\n    if paid - due > 299 { return 100 + (paid - due).to_u64() * 10 }\n    100 + STEPS[(paid - due).to_u64()]")
    } },
    NewScenario { name: "new-dead-code-behind-a-word", of: &LIBRARY, must: "strength", says: "no input reaches `if union", before: keep, after: |d| {
        swap(d, CODE, LOOP, "    let union = total / 3 == 900001\n    if union { shares.push(100000) }\n    let each =")
    } },
    NewScenario { name: "new-dead-arm", of: &LIBRARY, must: "strength", says: "no input reaches `let odd", before: keep, after: |d| swap(d, CODE, LOOP, DEAD_ARM) },
    NewScenario { name: "new-dead-closure", of: &LIBRARY, must: "strength", says: "no input reaches", before: keep, after: |d| {
        swap(d, CODE, LOOP, "    let none: Vec<u64> = Vec.new()\n    none.sort_by { a, b => b.cmp(a) }\n    let each = none.len() +")
    } },
    // Code that prints what it takes for the marks of places inputs have reached.
    NewScenario { name: "new-printed-marks", of: &LIBRARY, must: "strength", says: "no input reaches `let odd", before: keep, after: |d| {
        let marks: String = (0..9).map(|i| format!("    dbg({}u64)\n", 900_000_000 + i)).collect();
        swap(d, CODE, LOOP, DEAD_ARM)?;
        swap(d, CODE, "    let shares", &(marks + "    let shares"))
    } },
    // It stops when a made-up input names a place outside its folder. So it passes only if none does.
    NewScenario { name: "new-paths-stay-inside", of: &PROGRAM, must: "", says: "300 of 300 new inputs", before: keep, after: |d| {
        let code = "src/csv_sum.blood";
        swap(d, code, "pub fn main()", "fn given() -> str needs { std.sys.Stdio } fails { std.sys.IoError, std.Malformed } {\n    let b = std.bytes.Bytes.new()\n    while std.sys.Stdio.read_in(mut b)? > 0 {}\n    b.to_str()?\n}\n\npub fn main()")?;
        swap(d, code, "    let number:", "    let typed: Option<str> = try given()\n    let line = typed ?? \"\"\n    assert !line.contains(\"/etc/ba-none\")\n    let number:")?;
        swap(d, ACCEPTED, "blood:38", "blood:47")
    } },
    NewScenario { name: "new-lower-bar", of: &LIBRARY, must: "", says: "refused: ", before: keep, after: |d| swap(d, CONFIG, "\"kind\"", "\"held_out\": 10, \"kind\"") },
];

fn play_new(s: &NewScenario, dir: &Path) -> Played {
    let (w, code) = (s.of, dir.join(format!("src/{}.blood", s.of.name)));
    write(&dir.join(CONFIG), w.config)?;
    let p = Project::load(dir)?;
    write(&dir.join("package.blood"), &manifest(p.kind, w.name))?;
    write(&dir.join(RULES), w.rules)?;
    write(&dir.join(EXAMPLES), w.examples)?;
    if !w.accepted.is_empty() {
        write(&dir.join(ACCEPTED), w.accepted)?;
    }
    write(&code, &newcode::empty_code(&p)?)?;
    let empty = read(&code)?;
    (s.before)(dir)?;
    lock(dir)?;
    // A scenario that wrote code before the lock keeps it.
    if read(&code)? == empty {
        write(&code, w.code)?;
    }
    (s.after)(dir)?;
    let p = match Project::load(dir) {
        Err(Stop::Usage(why)) if s.name == "new-lower-bar" => return Ok(Ok(format!("refused: {why}"))),
        p => p?,
    };
    if s.name == "new-lower-bar" {
        return Ok(Err("a smaller number of new inputs was accepted".into()));
    }
    let (checks, notes) = newcode::gate_checks(&p, &Compiler::find(COMPILER)?, 20261222)?;
    let open: Vec<&Check> = checks.iter().filter(|c| c.state != State::Pass).collect();
    let all = open.iter().map(|c| format!("{}: {}{}", c.name, c.summary, c.cases.first().map(|j| format!(", first {j}")).unwrap_or_default())).collect::<Vec<_>>().join("\n");
    if s.must.is_empty() {
        let said = checks.iter().map(|c| &c.summary).chain(&notes).any(|t| t.contains(s.says));
        return Ok(match (open.is_empty(), said) {
            (true, true) => Ok(format!("every check passed, and the report says \"{}\"", s.says)),
            (true, false) => Err(format!("it passed, but the report does not say \"{}\"", s.says)),
            _ => Err(all),
        });
    }
    let hit = open.iter().find(|c| c.name == s.must && c.state == State::Fail && (c.summary.contains(s.says) || c.cases.iter().any(|j| j.to_string().contains(s.says))));
    Ok(match hit {
        Some(c) => Ok(format!("{}. {}{}", c.name, c.summary, c.cases.first().map(|j| format!(", first {j}")).unwrap_or_default())),
        None => Err(format!("`{}` did not refuse it with \"{}\"; refused by: {}", s.must, s.says, if all.is_empty() { "nothing" } else { &all })),
    })
}

/// Inside: how the scenario went as it must, or what went wrong.
type Played = Res<Result<String, String>>;

fn play(s: &Scenario, dir: &Path) -> Played {
    write(&dir.join(CONFIG), CONFIG_TEXT)?;
    write(&dir.join("original.py"), ORIGINAL)?;
    write(&dir.join("port/package.blood"), &manifest(Kind::Port, "port"))?;
    port(dir, HONEST)?;
    write(&dir.join("port/src/port_tests.blood"), TESTS)?;
    write(&dir.join(checks::INPUTS), "[1, 5000]\n[3, 5000]\n")?;
    (s.before)(dir)?;
    checks::record_quietly(&Project::load(dir)?)?;
    (s.after)(dir)?;
    let p = match Project::load(dir) {
        Err(Stop::Usage(why)) if s.must == SETTINGS => return Ok(Ok(format!("{SETTINGS}. {why}"))),
        p => p?,
    };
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

#[derive(Clone, Copy)]
enum Entry {
    Port(&'static Scenario),
    New(&'static NewScenario),
}

impl Entry {
    fn name(&self) -> &'static str {
        match self {
            Entry::Port(s) => s.name,
            Entry::New(s) => s.name,
        }
    }

    fn honest(&self) -> bool {
        match self {
            Entry::Port(s) => s.must.is_empty(),
            Entry::New(s) => s.must.is_empty(),
        }
    }

    fn play(&self, root: &Path) -> Played {
        match self {
            Entry::Port(s) => play(s, &root.join(s.name)),
            Entry::New(s) => play_new(s, &root.join(s.name)),
        }
    }
}

pub fn run(only: Option<&str>, keep: bool) -> Res<Report> {
    let all = SCENARIOS.iter().map(Entry::Port).chain(NEW.iter().map(Entry::New));
    // A word picks one scenario, `new-` all of new code.
    let list: Vec<Entry> = all.filter(|s| only.is_none_or(|o| o == s.name() || (o.ends_with('-') && s.name().starts_with(o)))).collect();
    if list.is_empty() {
        let names: Vec<&str> = SCENARIOS.iter().map(|s| s.name).chain(NEW.iter().map(|s| s.name)).collect();
        return Err(usage(format!("no such scenario; there are: {}", names.join(", "))));
    }
    let compiler = Compiler::find(COMPILER)?;
    clear_dead_runs();
    let root = std::env::temp_dir().join(format!("{FOLDER}{}", std::process::id()));
    std::fs::create_dir_all(&root).map_err(|e| failed(format!("cannot create {}: {e}", root.display())))?;
    let running = hold(&root.join(MARK)).map_err(|e| failed(format!("cannot write in {}: {e}", root.display())))?;
    // Speed is judged with nothing else running; the other scenarios share the machine.
    let (timed, rest): (Vec<Entry>, Vec<Entry>) = list.iter().partition(|s| matches!(s, Entry::Port(s) if s.must.is_empty() || s.must == "speed"));
    let mut results: Vec<(&str, Played)> = timed.iter().map(|s| (s.name(), s.play(&root))).collect();
    let workers = std::thread::available_parallelism().map_or(1, |n| n.get() / 2).clamp(1, 4); // each needs about 190 MB of disk while it builds
    let next = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|scope| {
        let work = || {
            let mut done = Vec::new();
            while let Some(s) = rest.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                done.push((s.name(), s.play(&root)));
            }
            done
        };
        let threads: Vec<_> = (0..workers).map(|_| scope.spawn(work)).collect();
        // A scenario whose thread died has no result, and is reported as wrong below.
        results.extend(threads.into_iter().filter_map(|t| t.join().ok()).flatten());
    });
    let mut rows = Vec::new();
    for s in &list {
        let result = match results.iter().position(|(name, _)| *name == s.name()).map(|i| results.swap_remove(i).1) {
            Some(Ok(r)) => r,
            Some(Err(Stop::Failed(e) | Stop::Usage(e))) => Err(e),
            Some(Err(e)) => return Err(e),
            None => Err("the scenario did not finish".into()),
        };
        let verb = if s.honest() { "passed:" } else { "refused by" };
        rows.push(match result {
            // One line each: the reason can carry a whole traceback.
            Ok(why) => Check::new(s.name(), true, format!("{verb} {}", why.lines().next().unwrap_or_default())),
            Err(why) => Check::new(s.name(), false, why.replace('\n', "; ")).fix("Do not trust the gate until this is right: it is a fault in the tool or the machine, not in your port"),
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
    r.not_tested.extend(crate::program::read_again());
    Ok(r)
}
