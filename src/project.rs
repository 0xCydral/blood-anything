//! A port project on disk: `blood-anything.json`, the original, `port/` and the recording.

use crate::inputs::{Domain, Literals};
use crate::types::{FloatRule, Signature, Type, is_name};
use crate::{Res, failed, usage};
use serde_json::{Map, Value as Json, json};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

pub const CONFIG: &str = "blood-anything.json";
/// What must hold for every input of new code.
pub const RULES: &str = "rules.blood";
/// The compiler release the tool was tested with. Another one must be asked for by name.
pub const COMPILER: &str = "0.0.19";

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    /// Replaces an original, which is the judge.
    Port,
    /// New code: one function, judged by examples and rules.
    Library,
    /// New code: a command, judged the same way by its output, exit code and files.
    Program,
}

/// What a program is given and what it does, written as a signature so that one tool serves both.
const PROGRAM: &str = "(args: [str], stdin: str, files: [File]) -> Outcome";

/// A record type: its name and its fields.
pub type Record = (String, Vec<(String, Type)>);

#[derive(Clone)]
pub struct Project {
    pub kind: Kind,
    /// The Blood package with the code: `port`, or the project's own name.
    pub package: String,
    pub dir: PathBuf,
    pub name: String,
    pub sig: Signature,
    pub sig_text: String,
    pub records: Map<String, Json>,
    pub command: Vec<String>,
    /// The original's own source files. A change in one makes the recording stale.
    pub files: Vec<String>,
    pub domain: Domain,
    pub floats: FloatRule,
    pub cases: usize,
    pub seed: u64,
    pub held_out: usize,
    pub max_refused: usize,
    pub min_speedup: f64,
    pub batch: usize,
    pub timeout: Duration,
    pub compiler: String,
    /// Recursion is refused unless this is set. Every checked call then runs on a thread with this much stack.
    pub recursion_stack_kb: Option<usize>,
    /// Everything that decides what a recorded case means.
    pub settings: Json,
}

pub fn sha(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

pub fn read(path: &Path) -> Res<Vec<u8>> {
    std::fs::read(path).map_err(|e| failed(format!("cannot read {}: {e}", path.display())))
}

pub fn write(path: &Path, text: &str) -> Res<()> {
    if let Some(p) = path.parent() {
        std::fs::create_dir_all(p).map_err(|e| failed(format!("cannot create {}: {e}", p.display())))?;
    }
    std::fs::write(path, text).map_err(|e| failed(format!("cannot write {}: {e}", path.display())))
}

const KEYS: [&str; 16] = [
    "kind", "name", "signature", "records", "original", "domain", "floats", "cases", "seed", "held_out", "max_refused",
    "min_speedup", "batch", "timeout_seconds", "compiler", "recursion_stack_kb",
];

impl Project {
    pub fn load(dir: &Path) -> Res<Project> {
        let path = dir.join(CONFIG);
        let text = std::fs::read_to_string(&path).map_err(|e| usage(format!("cannot read {}: {e} (start with `new`)", path.display())))?;
        // Everything in `.work` is written and cleared without asking, so it must be a real folder in the project.
        let work = dir.join(".work");
        let inside = std::fs::read_dir(&work).into_iter().flatten().flatten().map(|e| e.path());
        for path in std::iter::once(work.clone()).chain(inside) {
            if std::fs::symlink_metadata(&path).is_ok_and(|m| m.file_type().is_symlink()) {
                return Err(usage(format!("{} is a link; the tool clears that folder, so it must not lead anywhere else", path.display())));
            }
        }
        Project::from_json(dir, &serde_json::from_str(&text).map_err(|e| usage(format!("{CONFIG}: {e}")))?)
    }

    pub fn from_json(dir: &Path, j: &Json) -> Res<Project> {
        let bad = |k: &str, want: &str| usage(format!("{CONFIG}: \"{k}\" must be {want}"));
        let top = j.as_object().ok_or_else(|| usage(format!("{CONFIG} must hold an object")))?;
        if let Some(k) = top.keys().find(|k| !KEYS.contains(&k.as_str())) {
            return Err(usage(format!("{CONFIG}: unknown setting \"{k}\"")));
        }
        let text_of = |k: &str| j.get(k).and_then(Json::as_str).ok_or_else(|| bad(k, "text"));
        let number = |k: &str, default: u64| match j.get(k) {
            None => Ok(default),
            Some(v) => v.as_u64().ok_or_else(|| bad(k, "a whole number, 0 or more")),
        };
        let texts = |k: &str| -> Res<Vec<String>> {
            let list = j["original"][k].as_array().filter(|a| !a.is_empty()).ok_or_else(|| bad("original", "{\"command\": [..], \"files\": [..]}"))?;
            list.iter().map(|x| x.as_str().map(String::from).ok_or_else(|| bad("original", "made of text"))).collect()
        };
        let name = text_of("name")?.to_string();
        if !is_name(&name) {
            return Err(bad("name", "the function's name in lower case"));
        }
        let kind = match j.get("kind").map(Json::as_str) {
            None | Some(Some("port")) => Kind::Port,
            Some(Some("library")) => Kind::Library,
            Some(Some("program")) => Kind::Program,
            Some(_) => return Err(bad("kind", "\"port\", \"library\" or \"program\"")),
        };
        let package = if kind == Kind::Port { "port".to_string() } else { name.clone() };
        if kind != Kind::Port && ["port", "bridge", "rules", "program", "std", "test"].contains(&name.as_str()) {
            return Err(bad("name", "another word: this one is taken by the tool or by Blood"));
        }
        let records = match j.get("records") {
            None if kind == Kind::Program => {
                json!({"File": "name: str, content: str", "Outcome": "stdout: str, exit: i32, files: [File]"}).as_object().cloned().unwrap_or_default()
            }
            None => Map::new(),
            Some(r) => r.as_object().cloned().ok_or_else(|| bad("records", "an object"))?,
        };
        let sig_text = if kind == Kind::Program { PROGRAM } else { text_of("signature")? }.to_string();
        let sig = Signature::parse(&sig_text, &records, if kind == Kind::Program { "program" } else { &package })?;
        let floats = match j.get("floats") {
            None => FloatRule::Exact,
            Some(v) if v == "exact" => FloatRule::Exact,
            Some(v) => {
                let tol = v.get("relative").and_then(Json::as_f64).filter(|t| *t > 0.0 && *t < 1.0);
                FloatRule::Relative(tol.ok_or_else(|| bad("floats", "\"exact\" or {\"relative\": 1e-12}"))?)
            }
        };
        let min_speedup = match j.get("min_speedup") {
            None => 1.3,
            Some(v) => v.as_f64().filter(|x| *x > 0.0).ok_or_else(|| bad("min_speedup", "a number above 0"))?,
        };
        let (cases, seed) = (number("cases", 300)?, number("seed", 1)?);
        let standard = if kind == Kind::Program { 300 } else { 2000 };
        let (held_out, batch, seconds) = (number("held_out", standard)?, number("batch", 256)?, number("timeout_seconds", 10)?);
        if held_out < standard {
            return Err(bad("held_out", &format!("{standard} or more: the bar is the same for everybody")));
        }
        if cases == 0 || held_out == 0 || batch == 0 || seconds == 0 {
            return Err(usage(format!("{CONFIG}: cases, held_out, batch and timeout_seconds must be above 0")));
        }
        // Python, for one, has another name on Windows. The program and its files stay the same.
        let on_windows = cfg!(windows) && !j["original"]["windows_command"].is_null();
        let recursion_stack_kb = match j.get("recursion_stack_kb") {
            None => None,
            // Rust itself needs a few pages, and less than this fails before the port runs.
            Some(v) => Some(v.as_u64().filter(|n| *n >= 64).ok_or_else(|| bad("recursion_stack_kb", "a whole number, 64 or more"))? as usize),
        };
        // New code can have a second, simple version to be compared with. It does not have to.
        let has_original = kind == Kind::Port || j.get("original").is_some();
        let command = if has_original { texts(if on_windows { "windows_command" } else { "command" })? } else { vec![] };
        let domain = Domain::parse(j.get("domain"), &sig)?;
        let settings = json!({
            "name": name, "signature": sig_text, "records": records, "original": j.get("original"),
            "domain": j.get("domain"), "floats": j.get("floats"), "cases": cases, "seed": seed,
        });
        Ok(Project {
            dir: dir.to_path_buf(),
            files: if has_original { texts("files")? } else { vec![] },
            recursion_stack_kb,
            max_refused: number("max_refused", 0)? as usize,
            timeout: Duration::from_secs(seconds),
            compiler: j.get("compiler").map_or(Ok(COMPILER), |v| v.as_str().ok_or_else(|| bad("compiler", "text")))?.to_string(),
            cases: cases as usize,
            held_out: held_out as usize,
            batch: batch as usize,
            kind, package, name, sig, sig_text, records, command, domain, floats, seed, min_speedup, settings,
        })
    }

    pub fn original_hashes(&self) -> Res<BTreeMap<String, String>> {
        self.files.iter().map(|f| Ok((f.clone(), sha(&read(&self.dir.join(f))?)))).collect()
    }

    pub fn original_literals(&self) -> Res<Literals> {
        let mut l = Literals::default();
        for f in &self.files {
            l.read(&String::from_utf8_lossy(&read(&self.dir.join(f))?));
        }
        Ok(l)
    }

    /// The record types with their fields, as the Blood package defines them.
    pub fn record_types(&self) -> Res<Vec<Record>> {
        let package = if self.kind == Kind::Program { "program" } else { &self.package };
        let read = |name: &String| match Type::parse(name, &self.records, package)? {
            Type::Record(_, fields) => Ok((name.clone(), fields)),
            _ => Err(usage(format!("record `{name}` has the name of another type"))),
        };
        self.records.keys().map(read).collect()
    }

    /// Every file of the Blood package, with its path inside it, sorted.
    pub fn port_files(&self) -> Res<BTreeMap<String, Vec<u8>>> {
        fn walk(dir: &Path, prefix: &str, out: &mut BTreeMap<String, Vec<u8>>) -> Res<()> {
            let list = std::fs::read_dir(dir).map_err(|e| failed(format!("cannot read {}: {e}", dir.display())))?;
            for entry in list {
                let entry = entry.map_err(|e| failed(e.to_string()))?;
                let path = format!("{prefix}{}", entry.file_name().to_string_lossy());
                // The compiler's own cache, left by `blood map` and the like. It never enters the build either.
                if path == ".blood" {
                    continue;
                }
                let kind = entry.file_type().map_err(|e| failed(e.to_string()))?;
                if kind.is_dir() {
                    walk(&entry.path(), &format!("{path}/"), out)?;
                } else if kind.is_file() {
                    out.insert(path, read(&entry.path())?);
                } else {
                    return Err(failed(format!("{path} is a link; only plain files are allowed")));
                }
            }
            Ok(())
        }
        let mut out = BTreeMap::new();
        if self.kind == Kind::Port {
            walk(&self.dir.join("port"), "", &mut out)?;
        } else {
            // The folder also holds examples, callers and notes. Only these two are the package.
            out.insert("package.blood".into(), read(&self.dir.join("package.blood"))?);
            walk(&self.dir.join("src"), "src/", &mut out)?;
        }
        Ok(out)
    }

    pub fn port_hash(&self) -> Res<String> {
        let all: String = self.port_files()?.iter().map(|(p, b)| format!("{p} {}\n", sha(b))).collect();
        Ok(sha(all.as_bytes()))
    }

    /// The path a person knows for a file of the package.
    pub fn shown(&self, path: &str) -> String {
        if self.kind == Kind::Port { format!("port/{path}") } else { path.to_string() }
    }

    pub fn work(&self) -> PathBuf {
        self.dir.join(".work")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A link to a folder. On Windows a junction, which needs no special rights.
    fn link(to: &Path, at: &Path) {
        #[cfg(unix)]
        std::os::unix::fs::symlink(to, at).unwrap();
        #[cfg(windows)]
        assert!(std::process::Command::new("cmd").args(["/c", "mklink", "/J"]).arg(at.display().to_string().replace('/', "\\")).arg(to).output().unwrap().status.success());
    }

    #[test]
    fn a_work_folder_that_leads_elsewhere_is_refused() {
        let root = std::env::temp_dir().join(format!("blood-anything-link-{}", std::process::id()));
        let elsewhere = root.join("elsewhere");
        std::fs::create_dir_all(&elsewhere).unwrap();
        write(&elsewhere.join("mine.txt"), "keep").unwrap();
        for at in [".work", ".work/ws"] {
            let dir = root.join(at.replace(['.', '/'], "_"));
            write(&dir.join(CONFIG), "{}").unwrap();
            if at.contains('/') {
                std::fs::create_dir(dir.join(".work")).unwrap();
            }
            link(&elsewhere, &dir.join(at));
            let Err(crate::Stop::Usage(why)) = Project::load(&dir) else { panic!("{at} was accepted") };
            assert!(why.contains("is a link"), "{why}");
        }
        assert!(elsewhere.join("mine.txt").exists());
        std::fs::remove_dir_all(&root).unwrap();
    }
}
