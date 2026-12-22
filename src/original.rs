//! The program being replaced. It reads one JSON object per line and writes one per line:
//!
//! ```text
//! {"args":[7,2]}                      -> {"ok":3}  or  {"err":"why this input is refused"}
//! {"bench":[[7,2],[9,4]],"reps":100}  -> {"ns":48211}   its own time for reps x all cases
//! ```

use crate::project::Project;
use crate::types::Value;
use crate::{Res, failed, usage};
use crate::peer::Peer;
use serde_json::{Value as Json, json};
use std::io::{self, BufRead, BufReader};
use std::process::{ChildStdout, Command};
use std::time::Instant;

#[derive(Clone, Debug)]
pub enum Answer {
    Value(Value),
    /// The original itself reported an error for this input.
    Refused(String),
}

pub struct Original<'a> {
    project: &'a Project,
    peer: Peer<String>,
}

fn read_line(r: &mut BufReader<ChildStdout>) -> io::Result<String> {
    let mut s = String::new();
    if r.read_line(&mut s)? == 0 {
        return Err(io::ErrorKind::UnexpectedEof.into());
    }
    Ok(s)
}

/// Escapes everything outside ASCII. A program that reads its input in the system's code page, as Python does on
/// Windows, would otherwise see other text than the port does.
fn ascii(json: &str) -> String {
    let mut out = String::with_capacity(json.len());
    for c in json.chars() {
        if c.is_ascii() {
            out.push(c);
        } else {
            c.encode_utf16(&mut [0; 2]).iter().for_each(|unit| out += &format!("\\u{unit:04x}"));
        }
    }
    out
}

pub fn args_json(project: &Project, args: &[Value]) -> Json {
    args.iter().zip(&project.sig.args).map(|(v, (_, t))| v.to_json(t)).collect()
}

impl<'a> Original<'a> {
    pub fn start(project: &'a Project) -> Res<Original<'a>> {
        let mut cmd = Command::new(&project.command[0]);
        cmd.args(&project.command[1..]).current_dir(&project.dir);
        let peer = Peer::start(cmd, read_line)
            .map_err(|e| usage(format!("cannot start the original `{}`: {e}", project.command.join(" "))))?;
        Ok(Original { project, peer })
    }

    fn line(&mut self, request: &Json) -> Res<Json> {
        let text = ascii(&request.to_string());
        // A bench request holds hundreds of cases; its start is enough to recognise it.
        let shown: String = text.chars().take(120).collect();
        let answer = self
            .peer
            .ask(format!("{text}\n").as_bytes(), self.project.timeout)
            .map_err(|e| failed(format!("the original gave no answer to {shown}: {e}")))?;
        serde_json::from_str(&answer).map_err(|e| failed(format!("the original's answer to {shown} is not JSON ({e}): {answer}")))
    }

    pub fn answer(&mut self, args: &[Value]) -> Res<Answer> {
        let request = json!({"args": args_json(self.project, args)});
        let j = self.line(&request)?;
        if let Some(why) = j.get("err").and_then(Json::as_str) {
            return Ok(Answer::Refused(why.to_string()));
        }
        let ok = j.get("ok").ok_or_else(|| failed(format!("the original answered {request} with {j}, without \"ok\" or \"err\"")))?;
        let v = Value::from_json(ok, &self.project.sig.ret).map_err(|e| failed(format!("the original's answer to {request}: {e}")))?;
        Ok(Answer::Value(v))
    }

    /// Nanoseconds the original says it needed, or `None` when it has no bench support.
    pub fn bench(&mut self, cases: &Json, reps: u64) -> Res<Option<f64>> {
        let start = Instant::now();
        let j = self.line(&json!({"bench": cases, "reps": reps}))?;
        let wall = start.elapsed().as_nanos() as f64;
        let Some(ns) = j.get("ns").and_then(Json::as_f64) else { return Ok(None) };
        if ns <= 0.0 || ns > wall {
            return Err(failed(format!("the original claims {ns} ns of work, but its answer took {wall} ns")));
        }
        Ok(Some(ns))
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn requests_are_ascii_and_mean_the_same() {
        let j = serde_json::json!(["ñ日🩸\n", 1.5]);
        let text = super::ascii(&j.to_string());
        assert!(text.is_ascii());
        assert_eq!(serde_json::from_str::<serde_json::Value>(&text).unwrap(), j);
    }
}
