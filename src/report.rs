//! What a command has to say, once as short text and once as JSON. Both come from the same object, so they
//! cannot disagree. The full version, with every case and log line, goes to a file.

use crate::project::Project;
use serde_json::{Map, Value as Json, json};
use std::fmt::Write as _;
use std::io::Write as _;
use std::path::{Path, PathBuf};

/// Raised when a field changes its meaning or goes away. New fields can appear at any time.
pub const SCHEMA: u32 = 1;
/// Cases and log lines shown for one check; the details file has all of them.
const SHOWN: usize = 5;
/// Longer inputs are cut on screen.
const WIDTH: usize = 300;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum State {
    Pass,
    Fail,
    /// The check could not be made. This is never a pass.
    NotRun,
}

pub struct Check {
    pub name: String,
    pub state: State,
    /// One line.
    pub summary: String,
    /// `{"args", "expected", "actual"}`; `"error"` in place of `"actual"` when there was no answer. A planted mistake
    /// nobody noticed is `{"at", "change", "args"}`.
    pub cases: Vec<Json>,
    pub log: Vec<String>,
    pub cause: Option<String>,
    pub fix: Option<String>,
    /// `port/src/port.blood:12`
    pub at: Option<String>,
    pub counts: Option<Json>,
}

impl Check {
    pub fn new(name: &str, ok: bool, summary: String) -> Check {
        let state = if ok { State::Pass } else { State::Fail };
        Check { name: name.into(), state, summary, cases: vec![], log: vec![], cause: None, fix: None, at: None, counts: None }
    }

    pub fn not_run(name: &str, why: &str) -> Check {
        Check { state: State::NotRun, ..Check::new(name, false, why.into()) }
    }

    pub fn fix(mut self, fix: &str) -> Check {
        self.fix = Some(fix.into());
        self
    }

    pub fn at(mut self, place: Option<String>) -> Check {
        self.at = place;
        self
    }

    fn json(&self, limit: usize) -> Json {
        let state = match self.state {
            State::Pass => "pass",
            State::Fail => "fail",
            State::NotRun => "not_run",
        };
        let mut o = json!({"name": self.name, "state": state, "summary": self.summary});
        for (key, value) in [("cause", &self.cause), ("fix", &self.fix), ("at", &self.at)] {
            if let Some(v) = value {
                o[key] = json!(v);
            }
        }
        if let Some(c) = &self.counts {
            o["counts"] = c.clone();
        }
        if !self.cases.is_empty() {
            let cut = |c: &Json| if limit == usize::MAX { c.clone() } else { shorten(c) };
            o["cases"] = self.cases.iter().take(limit).map(cut).collect();
            o["cases_total"] = json!(self.cases.len());
        }
        if !self.log.is_empty() && (self.state != State::Pass || limit == usize::MAX) {
            o["log"] = json!(self.log.iter().take(limit).collect::<Vec<_>>());
        }
        o
    }

    fn text(&self, out: &mut String) {
        let word = match self.state {
            State::Pass => "ok     ",
            State::Fail => "FAIL   ",
            State::NotRun => "NOT RUN",
        };
        let _ = writeln!(out, "{word} {:<10} {}", self.name, self.summary);
        if self.state == State::Pass {
            return;
        }
        for c in self.cases.iter().take(SHOWN) {
            let c = shorten(c);
            let text = |k: &str| c[k].as_str().map_or_else(|| c[k].to_string(), String::from);
            let line = match (c.get("change"), c.get("error"), c.get("expected")) {
                (Some(_), ..) if c.get("args").is_some() => format!("{} {} shows for {}", text("at"), text("change"), text("args")),
                (Some(_), ..) => format!("{} {}", text("at"), text("change")),
                (_, Some(_), None) => format!("{} {}", text("args"), text("error")),
                (_, Some(_), _) => format!("{} expected {}, {}", text("args"), text("expected"), text("error")),
                _ => format!("{} expected {}, got {}", text("args"), text("expected"), text("actual")),
            };
            let _ = writeln!(out, "        {line}");
        }
        if self.cases.len() > SHOWN {
            let _ = writeln!(out, "        and {} more", self.cases.len() - SHOWN);
        }
        for l in self.log.iter().take(SHOWN) {
            let _ = writeln!(out, "        {l}");
        }
        for (word, value) in [("cause", &self.cause), ("fix", &self.fix), ("at", &self.at)] {
            if let Some(v) = value {
                let _ = writeln!(out, "        {word}: {v}");
            }
        }
    }
}

/// Replaces a long value by the start of its text and says so with `"cut": true`.
fn shorten(case: &Json) -> Json {
    let mut out = case.clone();
    for key in ["args", "expected", "actual", "error"] {
        let text = match &case[key] {
            Json::Null => continue,
            Json::String(s) => s.clone(),
            v => v.to_string(),
        };
        if text.chars().count() > WIDTH {
            out[key] = json!(text.chars().take(WIDTH).chain("...".chars()).collect::<String>());
            out["cut"] = json!(true);
        }
    }
    out
}

#[derive(Default)]
pub struct Report {
    pub command: String,
    /// `pass` only comes from `gate`. Others say `ok`, `fail`, `error` or `no_compiler`.
    pub verdict: &'static str,
    pub exit: u8,
    /// One line for a command that has no checks, or the reason it stopped.
    pub message: Option<String>,
    pub checks: Vec<Check>,
    pub not_tested: Vec<String>,
    pub data: Map<String, Json>,
    /// What to change before `next`, if anything.
    pub todo: Option<String>,
    /// The exact command to run next.
    pub next: Option<String>,
    /// Where `save` put the full version.
    pub details: Option<String>,
}

impl Report {
    pub fn new() -> Report {
        Report { verdict: "ok", ..Report::default() }
    }

    pub fn say(mut self, text: String) -> Report {
        self.message = Some(text);
        self
    }

    pub fn from_checks(checks: Vec<Check>) -> Report {
        let mut r = Report { checks, ..Report::new() };
        if r.checks.iter().any(|c| c.state != State::Pass) {
            r.verdict = "fail";
            r.exit = 1;
            r.todo = r.checks.iter().find(|c| c.state != State::Pass).and_then(todo);
        }
        r
    }

    fn json(&self, limit: usize) -> Json {
        let mut o = json!({"schema": SCHEMA, "command": self.command, "verdict": self.verdict, "exit": self.exit});
        if let Some(m) = &self.message {
            o["message"] = json!(m);
        }
        o["checks"] = self.checks.iter().map(|c| c.json(limit)).collect();
        o["not_tested"] = json!(self.not_tested);
        o["data"] = Json::Object(self.data.clone());
        o["todo"] = json!(self.todo);
        o["next"] = json!(self.next);
        o["details"] = json!(self.details);
        o
    }

    /// Writes the full version next to the build files.
    pub fn save(&mut self, p: &Project) {
        let path = details(p, &self.command);
        self.details = Some(path.display().to_string());
        let text = format!("{:#}\n", self.json(usize::MAX));
        if std::fs::create_dir_all(p.work()).and_then(|()| std::fs::write(&path, text)).is_err() {
            self.details = None;
        }
    }

    pub fn show(&self, as_json: bool) {
        let text = if as_json { format!("{}\n", self.json(SHOWN)) } else { self.text() };
        // A reader that stops early, like `head`, is no reason to fail.
        let _ = std::io::stdout().write_all(text.as_bytes());
    }

    fn text(&self) -> String {
        let mut out = String::new();
        self.checks.iter().for_each(|c| c.text(&mut out));
        let mut line = |word: &str, value: &str| {
            let _ = writeln!(out, "{word}{value}");
        };
        if let Some(m) = &self.message {
            line("", m);
        }
        if !self.not_tested.is_empty() {
            line("not tested: ", &self.not_tested.join("; "));
        }
        match self.verdict {
            "pass" => line("", "PASS"),
            "fail" if self.command == "gate" => line("", "NOT PASSED"),
            _ => {}
        }
        if let Some(t) = &self.todo {
            line("todo: ", t);
        }
        if let Some(n) = &self.next {
            line("next: ", n);
        }
        if let (Some(d), true) = (&self.details, self.exit != 0) {
            line("details: ", d);
        }
        out
    }
}

/// One file per command, so that a `diff` does not wipe what the last `gate` found.
pub fn details(p: &Project, command: &str) -> PathBuf {
    p.work().join(format!("{command}.json"))
}

fn todo(c: &Check) -> Option<String> {
    let fix = c.fix.as_ref()?;
    Some(match &c.at {
        Some(at) => format!("{at}: {fix}"),
        None => fix.clone(),
    })
}

/// `blood-anything -C DIR WORDS`, ready to paste.
pub fn command(dir: &Path, words: &str) -> String {
    let dir = dir.display().to_string();
    match dir.as_str() {
        "." => format!("blood-anything {words}"),
        d if d.contains(' ') => format!("blood-anything -C \"{d}\" {words}"),
        d => format!("blood-anything -C {d} {words}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failure_is_short_on_screen_and_whole_in_the_file() {
        let mut c = Check::new("recorded", false, "2 of 9".into()).fix("round").at(Some("port/src/port.blood:4".into()));
        c.cases = (0..7).map(|i| json!({"args": [i, "x".repeat(400)], "expected": 1, "actual": 2})).collect();
        let r = Report::from_checks(vec![Check::new("sources", true, "fine".into()), c]);
        assert_eq!((r.verdict, r.exit), ("fail", 1));
        assert_eq!(r.todo.as_deref(), Some("port/src/port.blood:4: round"));
        let (short, long) = (r.json(SHOWN), r.json(usize::MAX));
        assert_eq!(short["checks"][1]["cases"].as_array().unwrap().len(), 5);
        assert_eq!((&short["checks"][1]["cases"][0]["cut"], &short["checks"][1]["cases_total"]), (&json!(true), &json!(7)));
        assert_eq!(long["checks"][1]["cases"].as_array().unwrap().len(), 7);
        assert_eq!(long["checks"][1]["cases"][6]["args"][0], 6);
    }

    #[test]
    fn a_check_that_did_not_run_is_never_ok() {
        let r = Report::from_checks(vec![Check::not_run("speed", "no bench")]);
        assert_eq!((r.verdict, r.exit), ("fail", 1));
    }
}
