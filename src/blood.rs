//! Everything that touches the Blood compiler: finding it, the generated C bridge, and the real
//! `blood check`, `blood test` and `blood build`.

use crate::project::{Kind, Project, RULES, read, sha, write};
use crate::calls;
use crate::hints;
use crate::report::{Check, State};
use crate::types::{Signature, Type};
use crate::{Res, Stop, failed};
use serde_json::{Value as Json, json};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// How to get the compiler on Linux x86-64, with the checksum of the release archive.
pub const INSTALL: &str = "curl -fsSLO https://github.com/anomalyco/blood/releases/download/v0.0.19/blood-0.0.19-linux-x86_64.tar.gz && echo '1ed9c1a22f26a5de04901a0cd2ac4e5dc86fc74dc1151231d30cc01f88a1b9c8  blood-0.0.19-linux-x86_64.tar.gz' | sha256sum -c - && mkdir -p ~/blood-0.0.19 && tar xzf blood-0.0.19-linux-x86_64.tar.gz -C ~/blood-0.0.19 && export BLOOD=~/blood-0.0.19/blood";

/// SHA-256 of the `blood` binary inside `blood-0.0.19-linux-x86_64.tar.gz`, the build this tool was tested with.
const TESTED_BINARY: &str = "64eca06fd298496edcc7b99600f6f7dbee20939b64cfa46b2c255155e76c573d";

/// SHA-256 of `blood.exe` in our unofficial Windows build of the same source, which this tool was tested with too.
const TESTED_WINDOWS: &str = "8c3088118a82124538ce87ea9267c2d468a7f6eb474b35f76230ec583c62fa7f";

/// The only `package.blood` the gate accepts. A program may use files, its arguments and its three streams.
pub fn manifest(kind: Kind, package: &str) -> String {
    let caps = if kind == Kind::Program { ".Fs, .Stdio, .Env" } else { "" };
    format!("Package {{\n    name: \"{package}\"\n    src: \"src\"\n    caps: [{caps}]\n}}\n")
}

fn bridge_manifest(deps: &[&str]) -> String {
    let deps: Vec<String> = deps.iter().map(|d| format!("Dep {{ name: \"{d}\" }}")).collect();
    format!("Package {{\n    name: \"bridge\"\n    src: \"src\"\n    caps: []\n    deps: [{}]\n    ffi: Ffi {{ symbols: [\"ba_call\"] }}\n}}\n", deps.join(", "))
}

fn workspace(members: &[&str]) -> String {
    let list: Vec<String> = members.iter().map(|m| format!("\"{m}\"")).collect();
    format!("Workspace {{ members: [{}] }}\n", list.join(", "))
}

pub struct Compiler {
    pub path: PathBuf,
    pub version: String,
    pub sha: String,
}

impl Compiler {
    /// `$BLOOD`, else `blood` on `PATH`. A missing or different compiler stops the command: nothing is ever assumed.
    pub fn find(wanted: &str) -> Res<Compiler> {
        let none = |why: String| Stop::NoCompiler(format!("{why}\nNothing was built and nothing was checked. Install Blood {wanted} or set BLOOD to its path; `blood-anything doctor` gives the command."));
        let path = match std::env::var_os("BLOOD") {
            Some(p) => PathBuf::from(p),
            None => std::env::var_os("PATH")
                .and_then(|p| std::env::split_paths(&p).map(|d| d.join(format!("blood{}", std::env::consts::EXE_SUFFIX))).find(|p| p.is_file()))
                .ok_or_else(|| none("No Blood compiler: `blood` is not on PATH and BLOOD is not set.".into()))?,
        };
        // Absolute, because the compiler is started from other folders; not canonical, because Windows then writes `\\?\` in front.
        std::fs::metadata(&path).map_err(|e| none(format!("No Blood compiler at {}: {e}.", path.display())))?;
        let path = std::path::absolute(&path).map_err(|e| failed(e.to_string()))?;
        let out = Command::new(&path).arg("--version").stdin(Stdio::null()).output();
        let out = out.map_err(|e| none(format!("{} does not start: {e}.", path.display())))?;
        let version = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if !out.status.success() || !version.split_whitespace().any(|w| w.trim_start_matches('v') == wanted) {
            return Err(none(format!("{} is `{version}`, not Blood {wanted}.", path.display())));
        }
        let sha = sha(&read(&path)?);
        Ok(Compiler { path, version, sha })
    }

    pub fn json(&self) -> Json {
        json!({"version": self.version, "path": self.path.display().to_string(), "sha256": self.sha, "tested": self.sha == TESTED_BINARY || self.sha == TESTED_WINDOWS})
    }

    pub fn describe(&self) -> String {
        let known = match self.sha.as_str() {
            TESTED_BINARY => "the binary this tool was tested with",
            TESTED_WINDOWS => "our unofficial Windows build, which this tool was tested with",
            _ => "NOT the binary this tool was tested with",
        };
        format!("{} at {}, {known}", self.version, self.path.display())
    }
}

/// Collects the reader and writer functions, one pair per distinct type.
#[derive(Default)]
struct Bridge {
    seen: Vec<String>,
    code: String,
}

impl Bridge {
    /// Makes sure `read_N` and `write_N` exist for `ty` and returns N.
    fn codec(&mut self, ty: &Type) -> usize {
        let name = ty.blood_owned();
        if let Some(i) = self.seen.iter().position(|s| *s == name) {
            return i;
        }
        let (read, write) = match ty {
            Type::Int { bits: 8, signed: false } => ("r.u8()".into(), "w.push_u8(v)".into()),
            Type::Int { bits: 8, .. } => ("r.i8()".into(), "w.push_u8(v.to_u8())".into()),
            Type::Int { bits, signed } => (
                format!("r.{name}_le()"),
                if *signed { format!("w.push_u{bits}_le(v.to_u{bits}())") } else { format!("w.push_u{bits}_le(v)") },
            ),
            Type::F32 => (".Some(std.f32.from_bits(r.u32_le()?))".into(), "w.push_u32_le(v.to_bits())".into()),
            Type::F64 => (".Some(std.f64.from_bits(r.u64_le()?))".into(), "w.push_u64_le(v.to_bits())".into()),
            Type::Bool => ("r.bool()".into(), "w.push_u8(if v { 1u8 } else { 0u8 })".into()),
            Type::Str => (
                "let n = r.u32_le()?.to_u64()\n    let raw = r.take(n)?\n    let text = try { std.text.from_utf8_slice(raw)? } catch { std.Malformed { .. } => return .None }\n    .Some(text)".into(),
                "w.push_u32_le(v.len().to_u32())\n    w.push_bytes(v)".into(),
            ),
            // Bytes go over in one piece; one at a time, packing costs more than most ports.
            Type::List(t) if **t == (Type::Int { bits: 8, signed: false }) => (
                "let n = r.u32_le()?.to_u64()\n    let raw = r.take(n)?\n    .Some(raw.to_vec())".into(),
                "w.push_u32_le(v.len().to_u32())\n    w.push_bytes(v)".into(),
            ),
            Type::List(t) => {
                let i = self.codec(t);
                let t = t.blood_owned();
                (
                    format!("let n = r.u32_le()?.to_u64()\n    let v: Vec<{t}> = Vec.with_capacity<{t}>(if n < r.remaining() {{ n }} else {{ r.remaining() }})\n    for i in 0..n {{\n        v.push(read_{i}(mut r)?)\n    }}\n    .Some(v)"),
                    format!("w.push_u32_le(v.len().to_u32())\n    for x in v {{\n        write_{i}(mut w, x)\n    }}"),
                )
            }
            Type::Maybe(t) => {
                let i = self.codec(t);
                (
                    format!("if r.bool()? {{\n        let x = read_{i}(mut r)?\n        .Some(.Some(x))\n    }} else {{\n        .Some(.None)\n    }}"),
                    format!("if v is .Some(x) {{\n        w.push_u8(1u8)\n        write_{i}(mut w, x)\n    }} else {{\n        w.push_u8(0u8)\n    }}"),
                )
            }
            Type::Record(_, f) => {
                let ids: Vec<usize> = f.iter().map(|(_, t)| self.codec(t)).collect();
                let (mut read, mut write) = (String::new(), String::new());
                for ((n, _), i) in f.iter().zip(&ids) {
                    let _ = write!(read, "let f_{n} = read_{i}(mut r)?\n    ");
                    let _ = write!(write, "write_{i}(mut w, v.{n})\n    ");
                }
                let made: Vec<String> = f.iter().map(|(n, _)| format!("{n}: f_{n}")).collect();
                let _ = write!(read, ".Some({name} {{ {} }})", made.join(", "));
                (read, write.trim_end().into())
            }
        };
        let (read, write): (String, String) = (read, write);
        let i = self.seen.len();
        self.seen.push(name.clone());
        let _ = write!(
            self.code,
            "\npriv fn read_{i}(mut r: std.bytes.Reader) -> Option<{name}> {{\n    {read}\n}}\n\npriv fn write_{i}(mut w: std.bytes.Writer, v: {name}) {{\n    {write}\n}}\n"
        );
        i
    }
}

/// The Blood source that lets a C caller send many cases in one call.
pub fn bridge(p: &Project) -> String {
    let args: Vec<String> = p.sig.args.iter().map(|(n, _)| format!("a_{n}")).collect();
    bridge_to(&p.sig, &format!("{}.{}({})", p.package, p.name, args.join(", ")))
}

/// `call` is the Blood expression that gives the result; argument `x` is called `a_x` in it.
fn bridge_to(sig: &Signature, call: &str) -> String {
    let mut b = Bridge::default();
    let mut body = String::new();
    for (n, t) in &sig.args {
        let i = b.codec(t);
        let _ = writeln!(body, "    let a_{n} = read_{i}(mut r)?");
    }
    let ret = b.codec(&sig.ret);
    let _ = writeln!(body, "    let result: {} = {call}", sig.ret.blood_owned());
    format!(
        "/// Generated by blood-anything. The code is called here and nowhere else.\nnamespace bridge\n{}\npriv fn one(mut r: std.bytes.Reader, mut w: std.bytes.Writer) -> Option<()> {{\n{body}    write_{ret}(mut w, result)\n    .Some(())\n}}\n\n/// Answers `count` packed cases. Returns the bytes the results need, and writes them when `out` is large\n/// enough. `u64` MAX means the input did not decode.\n@export(\"ba_call\")\npub fn ba_call(count: u64, input: [u8], mut out: [u8]) -> u64 {{\n    let r = std.bytes.Reader.new(input)\n    let w = std.bytes.Writer.with_capacity(out.len())\n    for i in 0..count {{\n        if one(mut r, mut w).is_none() {{ return std.u64.MAX }}\n    }}\n    if !r.is_empty() {{ return std.u64.MAX }}\n    let need = w.len()\n    if need <= out.len() {{\n        std.slice.copy_bytes(mut out, w.view_of())\n    }}\n    need\n}}\n",
        b.code
    )
}

pub struct Build {
    pub steps: Vec<Check>,
    /// Only set when every step really succeeded and the library is there.
    pub lib: Option<PathBuf>,
    /// Circles of calls in the port. `None` when they were not looked for or could not be.
    pub recursion: Option<Vec<String>>,
}

const STEP_LIMIT: Duration = Duration::from_secs(900);

fn run(program: &Path, dir: &Path, name: &'static str, args: &[&str], log: &Path) -> Res<Check> {
    let start = Instant::now();
    let file = std::fs::File::create(log).map_err(|e| failed(e.to_string()))?;
    let copy = file.try_clone().map_err(|e| failed(e.to_string()))?;
    let mut child = Command::new(program)
        .args(args)
        .current_dir(dir)
        .env("NO_COLOR", "1")
        .stdin(Stdio::null())
        .stdout(file)
        .stderr(copy)
        .spawn()
        .map_err(|e| failed(format!("{} does not start: {e}", program.display())))?;
    let status = loop {
        if let Some(s) = child.try_wait().map_err(|e| failed(e.to_string()))? {
            break Some(s);
        }
        if start.elapsed() > STEP_LIMIT {
            let _ = child.kill();
            let _ = child.wait();
            break None;
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    let text = String::from_utf8_lossy(&read(log)?).trim().to_string();
    let how = status.map_or("stopped after 15 minutes".to_string(), |s| s.to_string());
    let ok = status.is_some_and(|s| s.success());
    let what: Vec<&str> = args.iter().copied().take_while(|a| !a.starts_with("-o") && !a.starts_with('/')).take(3).collect();
    let line = format!("`{} {}` {how}, {:.1} s", program.file_stem().unwrap_or_default().to_string_lossy(), what.join(" "), start.elapsed().as_secs_f32());
    let mut check = Check::new(name, ok, line);
    // The exact call first, so that it can be repeated by hand.
    check.log = std::iter::once(format!("{} {}", program.display(), args.join(" "))).chain(text.lines().filter(|l| !l.trim().is_empty()).map(String::from)).collect();
    if !ok {
        check.log.remove(0);
        let (code, place) = hints::read(&text);
        check.fix = code.as_deref().and_then(hints::fix).or_else(|| test_hint(name, &text)).or_else(|| long_path_hint(&text));
        check.cause = code;
        check.at = place;
    }
    Ok(check)
}

fn test_hint(step: &str, text: &str) -> Option<String> {
    let fix = match step {
        "test" if text.contains("no matching tests") => "Write at least one test in port/src/port_tests.blood",
        "test" if text.contains("assert failed") => "The project's own test fails: correct the code, or the test if that is what is wrong",
        _ => return None,
    };
    Some(fix.into())
}

/// A `blood.exe` linked without the long-path manifest says only `rejected emit: I/O errno 2`.
fn long_path_hint(text: &str) -> Option<String> {
    (cfg!(windows) && text.contains("I/O errno 2")).then(|| "The folder path is probably too long for this blood.exe: use a shorter folder, or link it with scripts/blood.manifest".into())
}

/// What a build leaves in `.work`: the library behind the bridge, or the program itself.
fn output(p: &Project) -> String {
    if p.kind == Kind::Program {
        format!("{}{}", p.name, std::env::consts::EXE_SUFFIX)
    } else {
        format!("{}bridge{}", std::env::consts::DLL_PREFIX, std::env::consts::DLL_SUFFIX)
    }
}

/// Writes the workspace: the package, and for everything but a program the bridge to it.
fn lay_out(p: &Project, ws: &Path) -> Res<()> {
    for (path, bytes) in p.port_files()? {
        let text = String::from_utf8(bytes).map_err(|_| failed(format!("{} is not text", p.shown(&path))))?;
        write(&ws.join(&p.package).join(&path), &text)?;
    }
    if p.kind == Kind::Program {
        return write(&ws.join("workspace.blood"), &workspace(&[&p.package]));
    }
    write(&ws.join("workspace.blood"), &workspace(&[&p.package, "bridge"]))?;
    write(&ws.join("bridge/package.blood"), &bridge_manifest(&[&p.package]))?;
    write(&ws.join("bridge/src/bridge.blood"), &bridge(p))
}

/// A workspace that stays warm, for building many variants of the code one after the other.
pub struct Shop<'a> {
    compiler: &'a Compiler,
    project: &'a Project,
    dir: PathBuf,
    built: usize,
}

impl<'a> Shop<'a> {
    pub fn open(project: &'a Project, compiler: &'a Compiler, name: &str) -> Res<Shop<'a>> {
        let dir = std::path::absolute(project.work().join(name)).map_err(|e| failed(e.to_string()))?;
        clear(&dir)?;
        lay_out(project, &dir)?;
        Ok(Shop { compiler, project, dir, built: 0 })
    }

    pub fn put(&self, path: &str, text: &str) -> Res<()> {
        write(&self.dir.join(&self.project.package).join(path), text)
    }

    /// A quick build. `Err` holds what the compiler said.
    pub fn build(&mut self) -> Res<Result<PathBuf, String>> {
        self.built += 1;
        // A new name each time: a library that is still loaded cannot be written over.
        let out = self.dir.join(format!("{}-{}", self.built, output(self.project)));
        let (entry, out_text) = (format!("{}.main", self.project.package), out.to_string_lossy().into_owned());
        let args: &[&str] = if self.project.kind == Kind::Program {
            &["build", &entry, "--dev", "-o", &out_text]
        } else {
            &["build", "bridge", "--dev", "--emit", "cdylib", "-o", &out_text]
        };
        let step = run(&self.compiler.path, &self.dir, "build", args, &self.dir.join("build.txt"))?;
        Ok(if step.state == State::Pass && out.is_file() { Ok(out) } else { Err(step.log.join("\n")) })
    }

    /// Everything `blood test` prints, and whether it passed.
    pub fn test(&self) -> Res<(bool, String)> {
        let step = run(&self.compiler.path, &self.dir, "test", &["test"], &self.dir.join("test.txt"))?;
        Ok((step.state == State::Pass, step.log.join("\n")))
    }
}

impl Drop for Shop<'_> {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// Builds `rules.blood` into a library of its own that answers one yes or no per rule. The rules see the types of
/// the code and never the code itself, so a rule cannot simply ask the code whether it is right.
pub fn build_rules(p: &Project, sig: &Signature, names: &[String], c: &Compiler) -> Res<(Check, PathBuf)> {
    let work = std::path::absolute(p.work()).map_err(|e| failed(e.to_string()))?;
    let ws = work.join("rules");
    clear(&ws)?;
    let types = if p.kind == Kind::Program { "program" } else { &p.package };
    let mut text = format!("namespace {types}\n");
    for (name, fields) in p.record_types()? {
        let fields: Vec<String> = fields.iter().map(|(n, t)| format!("pub {n}: {}", t.blood_owned().replace(&format!("{types}."), ""))).collect();
        let _ = write!(text, "\npub struct {name} {{ {} }}\n", fields.join(", "));
    }
    let args: Vec<String> = sig.args.iter().map(|(n, _)| format!("a_{n}")).collect();
    let calls: Vec<String> = names.iter().map(|n| format!("rules.{n}({})", args.join(", "))).collect();
    write(&ws.join("workspace.blood"), &workspace(&[types, "rules", "bridge"]))?;
    write(&ws.join(types).join("package.blood"), &manifest(Kind::Library, types))?;
    write(&ws.join(types).join(format!("src/{types}.blood")), &text)?;
    write(&ws.join("rules/package.blood"), &manifest(Kind::Library, "rules").replace("caps: []", &format!("caps: []\n    deps: [Dep {{ name: \"{types}\" }}]")))?;
    write(&ws.join("rules/src/rules.blood"), &String::from_utf8_lossy(&read(&p.dir.join(RULES))?))?;
    write(&ws.join("bridge/package.blood"), &bridge_manifest(&[types, "rules"]))?;
    write(&ws.join("bridge/src/bridge.blood"), &bridge_to(sig, &format!("[{}]", calls.join(", "))))?;
    let lib = work.join(format!("{}rules{}", std::env::consts::DLL_PREFIX, std::env::consts::DLL_SUFFIX));
    let _ = std::fs::remove_file(&lib);
    let step = run(&c.path, &ws, "rules", &["build", "bridge", "--emit", "cdylib", "-o", &lib.to_string_lossy()], &work.join("rules.txt"))?;
    let _ = std::fs::remove_dir_all(ws.join(".blood"));
    Ok((step, lib))
}

/// Builds the code and then drops the compiler's cache, about 190 MB that no later build would use.
pub fn build(p: &Project, c: &Compiler, windows: Option<&Path>) -> Res<Build> {
    let built = build_in_workspace(p, c, windows);
    // A virus scanner can hold a file for a moment. The next build clears the folder anyway.
    let _ = std::fs::remove_dir_all(p.work().join("ws").join(".blood"));
    built
}

/// Copies the code into a fresh workspace and builds it there, so no old result or stray file can take part.
/// With `windows`, that folder also receives a bundle: COFF objects that a Windows PC can link without Blood.
fn build_in_workspace(p: &Project, c: &Compiler, windows: Option<&Path>) -> Res<Build> {
    let work = p.work();
    let ws = work.join("ws");
    clear(&ws)?;
    let _ = std::fs::remove_file(work.join(STAMP));
    let hash = p.port_hash()?;
    lay_out(p, &ws)?;
    let lib = work.join(output(p));
    let _ = std::fs::remove_file(&lib);
    let text = |p: PathBuf| p.to_string_lossy().into_owned();
    // The compiler runs inside the workspace, so every path it gets is absolute.
    let work = std::path::absolute(work).map_err(|e| failed(e.to_string()))?;
    let (lib_text, header, ir) = (text(work.join(output(p))), text(work.join("bridge.h")), work.join("windows-ir"));
    let own_ir = work.join("ir");
    let (ir_text, own_ir_text) = (text(ir.clone()), text(own_ir.clone()));
    let entry = format!("{}.main", p.package);
    let mut plan = vec![("check", vec!["check"])];
    // New code is judged by its examples and may have no test of its own. A port must have one.
    if p.kind == Kind::Port || has_tests(p)? {
        plan.push(("test", vec!["test"]));
    }
    if p.kind == Kind::Program {
        plan.push(("build", vec!["build", &entry, "-o", &lib_text]));
        plan.push(("calls", vec!["build", "--emit-ir", &entry, "-o", &own_ir_text]));
    } else {
        plan.push(("build", vec!["build", "bridge", "--emit", "cdylib", "--emit-header", &header, "-o", &lib_text]));
        plan.push(("calls", vec!["build", "--emit-ir", "bridge", "--cdylib", "-o", &own_ir_text]));
    }
    clear(&own_ir)?;
    if windows.is_some() {
        clear(&ir)?;
        plan.push(("windows-ir", vec!["build", "--emit-ir", "bridge", "--cdylib", "--target", WINDOWS, "-o", &ir_text]));
    }
    let mut steps = Vec::new();
    for (name, args) in plan {
        if name == "build" {
            // No answer may reach the library from a test file, so the library is built without them.
            for path in p.port_files()?.keys().filter(|path| path.ends_with(TEST_FILE)) {
                std::fs::remove_file(ws.join(&p.package).join(path)).map_err(|e| failed(e.to_string()))?;
            }
        }
        let step = run(&c.path, &ws, name, &args, &work.join(format!("{name}.txt")))?;
        let ok = step.state == State::Pass;
        steps.push(step);
        if !ok {
            return Ok(Build { steps, lib: None, recursion: None });
        }
    }
    if !lib.is_file() {
        steps.push(Check::new("library", false, "the compiler reported success but wrote nothing".into()));
        return Ok(Build { steps, lib: None, recursion: None });
    }
    let mut code = String::new();
    for ll in names(&own_ir, ".ll")? {
        code += &String::from_utf8_lossy(&read(&own_ir.join(ll))?);
    }
    let recursion = calls::recursion(&code, &p.package);
    if let Some(dir) = windows {
        let bundle = json!({"recursion": recursion, "port": hash, "bridge": sha(bridge(p).as_bytes()), "settings": p.settings, "compiler": {"version": c.version, "sha256": c.sha}});
        let ok = objects(&ir, dir, bundle, &work, &mut steps)?;
        if !ok {
            return Ok(Build { steps, lib: None, recursion: None });
        }
    }
    stamp(p, &hash, &lib)?;
    Ok(Build { steps, lib: Some(lib), recursion })
}

/// Whether the package has a test of its own.
pub fn has_tests(p: &Project) -> Res<bool> {
    Ok(p.port_files()?.values().any(|b| String::from_utf8_lossy(b).lines().any(|l| l.trim_start().starts_with("test \""))))
}

fn clear(dir: &Path) -> Res<()> {
    if dir.exists() {
        std::fs::remove_dir_all(dir).map_err(|e| failed(format!("cannot clear {}: {e}", dir.display())))?;
    }
    Ok(())
}

pub const TEST_FILE: &str = "_tests.blood";
const STAMP: &str = "stamp.json";
const WINDOWS: &str = "x86_64-pc-windows-msvc";
const BUNDLE: &str = "bundle.json";

fn stamp(p: &Project, port: &str, lib: &Path) -> Res<()> {
    write(&p.work().join(STAMP), &json!({"port": port, "library": sha(&read(lib)?), "settings": p.settings}).to_string())
}

fn names(dir: &Path, ending: &str) -> Res<Vec<String>> {
    let list = std::fs::read_dir(dir).map_err(|e| failed(format!("cannot read {}: {e}", dir.display())))?;
    let mut v: Vec<String> = list.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| n.ends_with(ending)).collect();
    v.sort();
    Ok(v)
}

/// Compiles the LLVM IR to Windows objects with Clang and writes down what they were made from.
fn objects(ir: &Path, dir: &Path, mut bundle: Json, logs: &Path, steps: &mut Vec<Check>) -> Res<bool> {
    let clang = std::env::var("BLOOD_CC").unwrap_or_else(|_| "clang".into());
    let shards = names(ir, ".ll")?;
    if shards.is_empty() {
        steps.push(Check::new("windows-obj", false, "the compiler wrote no LLVM IR".into()));
        return Ok(false);
    }
    // Only this tool's own bundle is ever cleared.
    if dir.join(BUNDLE).is_file() {
        clear(dir)?;
    }
    std::fs::create_dir_all(dir).map_err(|e| failed(e.to_string()))?;
    let dir = std::path::absolute(dir).map_err(|e| failed(e.to_string()))?;
    let mut made = serde_json::Map::new();
    for ll in &shards {
        let obj = ll.replace(".ll", ".obj");
        let out = dir.join(&obj).to_string_lossy().into_owned();
        let target = format!("--target={WINDOWS}");
        let step = run(Path::new(&clang), ir, "windows-obj", &["-c", "-O2", "-Wno-override-module", "-fms-runtime-lib=dll", &target, ll, "-o", &out], &logs.join("windows-obj.txt"))?;
        if step.state != State::Pass {
            steps.push(step);
            return Ok(false);
        }
        made.insert(obj, json!(sha(&read(Path::new(&out))?)));
    }
    steps.push(Check::new("windows-obj", true, format!("{clang} made {} objects in {}", made.len(), dir.display())));
    bundle["objects"] = Json::Object(made);
    write(&dir.join(BUNDLE), &format!("{bundle:#}\n"))?;
    Ok(true)
}

/// Windows import libraries the Blood runtime needs.
const WINDOWS_LIBS: [&str; 8] = [
    "msvcrt.lib", "ucrt.lib", "vcruntime.lib", "legacy_stdio_definitions.lib", "kernel32.lib", "synchronization.lib", "bcrypt.lib", "ws2_32.lib",
];

/// `link.exe` and the library folders of the newest Visual Studio tools and Windows SDK.
pub fn find_linker() -> Res<(PathBuf, Vec<String>)> {
    let newest = |base: PathBuf, probe: &str| -> Option<PathBuf> {
        let mut v: Vec<PathBuf> = std::fs::read_dir(base).ok()?.flatten().map(|e| e.path()).filter(|p| p.join(probe).is_file()).collect();
        v.sort();
        v.pop()
    };
    let mut tools = None;
    for root in ["C:/Program Files", "C:/Program Files (x86)"] {
        for year in ["2026", "2022"] {
            for edition in ["Enterprise", "Professional", "Community", "BuildTools"] {
                let base = PathBuf::from(format!("{root}/Microsoft Visual Studio/{year}/{edition}/VC/Tools/MSVC"));
                tools = tools.or_else(|| newest(base, "bin/Hostx64/x64/link.exe"));
            }
        }
    }
    let sdk = newest("C:/Program Files (x86)/Windows Kits/10/Lib".into(), "um/x64/kernel32.lib");
    let (Some(tools), Some(sdk)) = (tools, sdk) else {
        return Err(failed("no Visual Studio C++ Build Tools with a Windows SDK found".into()));
    };
    let libs = [tools.join("lib/x64"), sdk.join("ucrt/x64"), sdk.join("um/x64")];
    Ok((tools.join("bin/Hostx64/x64/link.exe"), libs.iter().map(|l| format!("/LIBPATH:{}", l.display())).collect()))
}

/// Links a bundle into a DLL on this PC. The bundle must belong to this very port and project file.
pub fn link(p: &Project, dir: &Path) -> Res<Build> {
    let bundle = read_bundle(dir)?;
    let _ = std::fs::remove_file(p.work().join(STAMP));
    let port = p.port_hash()?;
    let mut problem = None;
    if bundle["port"] != port {
        problem = Some("the port changed after the bundle was built".to_string());
    } else if bundle["settings"] != p.settings {
        problem = Some("the project file changed after the bundle was built".into());
    } else if bundle["bridge"] != sha(bridge(p).as_bytes()) {
        problem = Some("the bundle was built with another version of this tool".into());
    }
    let objects = bundle["objects"].as_object().cloned().unwrap_or_default();
    if objects.is_empty() || names(dir, ".obj")? != objects.keys().cloned().collect::<Vec<_>>() {
        problem = Some("the bundle's objects are not the ones it lists".into());
    }
    for (name, want) in &objects {
        if *want != sha(&read(&dir.join(name))?) {
            problem = Some(format!("{name} was changed after the bundle was built"));
        }
    }
    let from = |ok, detail| Check::new("bundle", ok, detail);
    if let Some(why) = problem {
        return Ok(Build { steps: vec![from(false, why).fix("Build it again on Linux with `build --windows DIR` and bring that folder here")], lib: None, recursion: None });
    }
    let mut steps = vec![from(true, format!("{} objects match the port; built elsewhere by {}", objects.len(), bundle["compiler"]["version"]))];
    let (linker, paths) = find_linker()?;
    std::fs::create_dir_all(p.work()).map_err(|e| failed(e.to_string()))?;
    let work = std::path::absolute(p.work()).map_err(|e| failed(e.to_string()))?;
    let lib = work.join(output(p));
    let _ = std::fs::remove_file(&lib);
    let mut args: Vec<String> = ["/NOLOGO", "/DLL", "/Brepro", "/MACHINE:X64", "/NODEFAULTLIB:libcmt"].map(String::from).into();
    args.extend(paths);
    args.push(format!("/IMPLIB:{}", work.join("bridge.lib").display()));
    args.push(format!("/OUT:{}", lib.display()));
    args.extend(objects.keys().cloned());
    args.extend(WINDOWS_LIBS.map(String::from));
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let step = run(&linker, dir, "link", &args, &work.join("link.txt"))?;
    let ok = step.state == State::Pass && lib.is_file();
    steps.push(step);
    if ok {
        stamp(p, &port, &lib)?;
    }
    let recursion = serde_json::from_value(bundle["recursion"].clone()).unwrap_or(None);
    Ok(Build { steps, lib: ok.then_some(lib), recursion })
}

pub fn read_bundle(dir: &Path) -> Res<Json> {
    let bytes = read(&dir.join(BUNDLE))?;
    serde_json::from_slice(&bytes).map_err(|e| failed(format!("{BUNDLE}: {e}")))
}

/// The library of the last `build` or `link`, if it still belongs to the port as it is now.
pub fn built(p: &Project) -> Res<PathBuf> {
    let lib = p.work().join(output(p));
    let stamp: Option<Json> = std::fs::read(p.work().join(STAMP)).ok().and_then(|b| serde_json::from_slice(&b).ok());
    let current = match &stamp {
        Some(s) => lib.is_file() && s["port"] == p.port_hash()? && s["library"] == sha(&read(&lib)?) && s["settings"] == p.settings,
        None => false,
    };
    if current { Ok(lib) } else { Err(failed("the code has no current build: run `blood-anything build` first".into())) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_compiler_is_not_a_failure_of_the_port_but_a_stop() {
        // PATH and BLOOD belong to the whole test process, so this uses a version no compiler has.
        assert!(matches!(Compiler::find("99.99.99"), Err(Stop::NoCompiler(_))));
    }
}
