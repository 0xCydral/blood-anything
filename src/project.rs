//! A port project on disk: `blood-anything.json`, the original, `port/` and the recording.

use crate::inputs::{Domain, Literals};
use crate::types::{FloatRule, Signature, is_name};
use crate::{Res, failed, usage};
use serde_json::{Map, Value as Json, json};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

pub const CONFIG: &str = "blood-anything.json";
/// The compiler release the tool was tested with. Another one must be asked for by name.
pub const COMPILER: &str = "0.0.19";

pub struct Project {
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

const KEYS: [&str; 15] = [
    "name", "signature", "records", "original", "domain", "floats", "cases", "seed", "held_out", "max_refused",
    "min_speedup", "batch", "timeout_seconds", "compiler", "recursion_stack_kb",
];

impl Project {
    pub fn load(dir: &Path) -> Res<Project> {
        let path = dir.join(CONFIG);
        let text = std::fs::read_to_string(&path).map_err(|e| usage(format!("cannot read {}: {e} (start with `init`)", path.display())))?;
        let j: Json = serde_json::from_str(&text).map_err(|e| usage(format!("{CONFIG}: {e}")))?;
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
        let records = match j.get("records") {
            None => Map::new(),
            Some(r) => r.as_object().cloned().ok_or_else(|| bad("records", "an object"))?,
        };
        let sig_text = text_of("signature")?.to_string();
        let sig = Signature::parse(&sig_text, &records)?;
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
        let (held_out, batch, seconds) = (number("held_out", 2000)?, number("batch", 256)?, number("timeout_seconds", 10)?);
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
        let command = texts(if on_windows { "windows_command" } else { "command" })?;
        let domain = Domain::parse(j.get("domain"), &sig)?;
        let settings = json!({
            "name": name, "signature": sig_text, "records": records, "original": j["original"],
            "domain": j.get("domain"), "floats": j.get("floats"), "cases": cases, "seed": seed,
        });
        Ok(Project {
            dir: dir.to_path_buf(),
            files: texts("files")?,
            recursion_stack_kb,
            max_refused: number("max_refused", 0)? as usize,
            timeout: Duration::from_secs(seconds),
            compiler: j.get("compiler").map_or(Ok(COMPILER), |v| v.as_str().ok_or_else(|| bad("compiler", "text")))?.to_string(),
            cases: cases as usize,
            held_out: held_out as usize,
            batch: batch as usize,
            name, sig, sig_text, records, command, domain, floats, seed, min_speedup, settings,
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

    /// Every file below `port/`, with its path relative to `port/`, sorted.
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
                    return Err(failed(format!("port/{path} is a link; a port holds plain files only")));
                }
            }
            Ok(())
        }
        let mut out = BTreeMap::new();
        walk(&self.dir.join("port"), "", &mut out)?;
        Ok(out)
    }

    pub fn port_hash(&self) -> Res<String> {
        let all: String = self.port_files()?.iter().map(|(p, b)| format!("{p} {}\n", sha(b))).collect();
        Ok(sha(all.as_bytes()))
    }

    pub fn work(&self) -> PathBuf {
        self.dir.join(".work")
    }
}
