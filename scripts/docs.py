#!/usr/bin/env python3
"""Proves the documentation with the real compiler, and builds the files that are made from it.

  scripts/docs.py check [FILE...]   every Blood block and every checked table row; needs Blood ($BLOOD or `blood`)
  scripts/docs.py make              writes llms.txt, llms-full.txt and the token counts in AGENTS.md
  scripts/docs.py make --check      fails when one of those is out of date; needs no compiler

What a block's first line says:
  ```blood                    must pass `blood check`, and its tests must pass
  ```blood error=CODE         must be refused with CODE
  ```blood trap=CODE          must pass `blood check`, and its test must stop with that trap
  ```blood file=PATH          must be the same text as the file PATH, which another command checks
  ```blood skip=REASON        is not checked; the reason is counted and printed
A block that starts with a statement is run inside a test. One without a `namespace` line gets one.

A table is checked when the line above it reads <!-- check KEY=COLUMN ... -->, columns counted from 1:
  right   must compile        wrong   must be refused (or trap)        code   the code `wrong` must give
  message   text that the compiler's answer to `wrong` must contain
The names a cell may use are in CONTEXT below. A cell without code is not checked.
"""
import os
import re
import shutil
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
PAGES = ["AGENTS.md", "docs/llm/new.md", "docs/llm/blood.md", "docs/llm/std.md", "docs/llm/porting.md",
         *(f"docs/llm/from-{x}.md" for x in ("python", "javascript", "lua", "rust", "c", "go")), "docs/llm/errors.md", "docs/llm/output.md",
         "docs/llm/example.md", "docs/llm/more.md", "docs/llm/embedding.md", "docs/llm/windows.md"]
SKILLS = ["skills/blood/SKILL.md", "skills/blood-port/SKILL.md"]
OTHERS = ["README.md", *SKILLS, "docs/llm/evaluation.md"]
VERSION = "0.0.19"
ITEM = re.compile(r"(pub|priv|fn|struct|enum|test|const|type|trait|impl|service|layer|linear|namespace)\b|@|///|/\*")
# Codes that stop a running program. Every other code is a refusal by the compiler.
TRAPS = {
    "integer_overflow", "bounds_check", "division_by_zero", "shift_out_of_bounds", "requires_violation", "ensures_violation",
    "step_budget_exceeded", "heap_budget_exceeded", "utf8_boundary", "assert failed", "refinement_violation",
}
CONTEXT_ITEMS = """
@derive(Copy, Eq) enum Op { Add, Sub, Mul }
struct P { x: f64, n: u64 = 0, name: str = "" }
enum Err { Empty, Bad { at: u64 } }
fn risky(n: u64) -> u64 fails { Err } { if n == 0 { fail .Empty }; n }
fn show(s: str) -> u64 { s.len() }
fn keep(move s: str) -> u64 { s.len() }
fn grow(mut v: Vec<u64>) { v.push(1) }
fn both(mut a: Vec<u64>, z: Vec<u64>) { a.push(z.len()) }
@budget(max_steps: 9) fn limited(q: u64) -> u64 { let a: u64 = 0; while a < q { a += 1 }; a }
fn js_string(x: f64) -> str { "$x" }
fn lua_mod(a: f64, b: f64) -> f64 { a - (a / b).floor() * b }
fn py_strip(s: str) -> str { s.trim() }
fn js_trim(s: str) -> str { s.trim() }
fn js_cmp(a: str, b: str) -> Ordering { a.cmp(b) }
fn go_g(x: f64) -> str { "$x" }
fn c_g(x: f64, precision: u64) -> str { "$x" }
"""
# A span that only names something, such as a type or a word of the other language, is not code to compile.
NAMES = re.compile(r"-?[\w.\\-]+(<.*>)?(\(\))?|\[T\]|ß|\?|mut \w: .+|fails \{ E \}|f\(\)\?|blood .+|@overflow\(wrap\)|false or 0|floor_mod")
CONTEXT_LETS = """
let x: f64 = 2.5
let y: f64 = 1.5
let n: u64 = 7
let k: u64 = 2
let i: i64 = -7
let j: i64 = 2
let w: u32 = 5
let c: u8 = 65
let b = true
let s = "a,b"
let t = "xyz"
let v: Vec<u64> = [3, 1, 2]
let fs: Vec<f64> = [3.0, 1.0, 2.0]
let names: Vec<str> = ["bo", "al"]
let o: Option<u64> = .Some(4)
let p = P { x: 1.0 }
let ps: Vec<P> = [P { x: 1.0, name: "a" }, P { x: 2.0, name: "b" }]
let op: Op = .Add
let m: Map<str, u64> = Map.new()
"""


def is_item(code):
    first = next((l for l in code.splitlines() if l.strip() and not re.match(r"\s*//(?!/)", l)), "")
    return bool(ITEM.match(first.strip()))


class Snippet:
    """One piece of Blood with what must happen to it."""

    def __init__(self, where, code, want, expect=None, message=None, context=False):
        self.where, self.want, self.expect, self.message = where, want, expect, message
        if context:
            items = [code] if is_item(code) else []
            body = "" if items else code
            code = CONTEXT_ITEMS + "\n".join(items) + '\ntest "cell" {\n' + CONTEXT_LETS + body + "\n()\n}\n"
        elif not is_item(code):
            code = 'test "block" {\n' + code + "\n()\n}\n"
        self.code = code

    def text(self, namespace):
        if re.search(r"^namespace ", self.code, re.M):
            return self.code
        # Three slashes above `namespace` would document nothing, so the line goes first.
        return f"namespace {namespace}\n{self.code}"


def cells(line):
    return [c.strip().replace("\\|", "|") for c in re.split(r"(?<!\\)\|", line.strip().strip("|"))] if line.strip().startswith("|") else []


def code_of(cell):
    """All code spans of a cell. A span fenced with two backticks may hold one."""
    return [a or b for a, b in re.findall(r"``\s?(.+?)\s?``(?!`)|`([^`]+)`", cell)]


def snippets(path):
    lines = path.read_text(encoding="utf-8").splitlines()
    name = path.relative_to(ROOT).as_posix()
    found, skipped, i = [], [], 0
    while i < len(lines):
        line, where = lines[i], f"{name}:{i + 1}"
        fence = re.match(r"(\s*)```(\w*)\s*(.*)$", line)
        table = re.match(r"<!-- check (.*?) -->", line)
        if fence:
            end = next(j for j in range(i + 1, len(lines)) if lines[j].strip() == "```")
            code, flags = "\n".join(l[len(fence[1]):] for l in lines[i + 1:end]), fence[3]
            i = end
            if fence[2] != "blood":
                pass
            elif flags.startswith("skip="):
                skipped.append(f"{where}: {flags[5:]}")
            elif flags.startswith("file="):
                source = (ROOT / flags[5:]).read_text(encoding="utf-8").strip()
                if source != code.strip():
                    raise SystemExit(f"{where}: differs from {flags[5:]}")
                skipped.append(f"{where}: the same text as {flags[5:]}")
            elif "=" in flags:
                kind, code_wanted = flags.split("=", 1)
                found.append(Snippet(where, code, kind, code_wanted))
            else:
                found.append(Snippet(where, code, "right"))
        elif table:
            col = {k: int(v) - 1 for k, v in (kv.split("=") for kv in table[1].split())}
            i += 3  # the comment, the header and the line below it
            while i < len(lines) and lines[i].startswith("|"):
                row, where = cells(lines[i]), f"{name}:{i + 1}"
                for code in [c for c in code_of(row[col["right"]]) if not NAMES.fullmatch(c)] if "right" in col else []:
                    found.append(Snippet(where, code, "right", context=True))
                if "wrong" in col:
                    expect = (code_of(row[col["code"]]) or [None])[0] if "code" in col else None
                    message = (code_of(row[col["message"]]) or [None])[0] if "message" in col else None
                    for code in code_of(row[col["wrong"]]):
                        kind = "trap" if expect in TRAPS else "error"
                        found.append(Snippet(where, code, kind, expect, message, context=True))
                i += 1
            continue
        i += 1
    return found, skipped


def compiler():
    path = os.environ.get("BLOOD") or shutil.which("blood")
    if not path:
        raise SystemExit("No Blood compiler: set BLOOD. Nothing was checked.")
    seen = subprocess.run([path, "--version"], capture_output=True, text=True).stdout
    if VERSION not in seen:
        raise SystemExit(f"These pages are for Blood {VERSION}, and this is {seen.strip()}. Nothing was checked.")
    return path


def blood(path, folder, *args):
    env = {**os.environ, "NO_COLOR": "1"}
    r = subprocess.run([path, *args], cwd=folder, capture_output=True, text=True, timeout=300, env=env)
    return r.returncode, r.stdout + r.stderr


def package(folder, files):
    folder.mkdir(parents=True)
    exports = ', ffi: Ffi { symbols: ["*"] }' if any("@export(" in text for text in files.values()) else ""
    (folder / "package.blood").write_text(f'Package {{ name: "doc"{exports} }}\n', encoding="utf-8")
    for name, text in files.items():
        (folder / name).write_text(text, encoding="utf-8")


def one(path, folder, snippet):
    """Runs one snippet by itself. Returns None, or what went wrong."""
    package(folder, {"a.blood": snippet.text("doc")})
    code, out = blood(path, folder, "check")
    if snippet.want == "error":
        if code == 0:
            return f"compiles, but must be refused with {snippet.expect}"
        if snippet.expect and not re.search(rf"\b{re.escape(snippet.expect)}\b", out):
            return f"must be refused with {snippet.expect}, but the answer is\n{out[:900]}"
        if snippet.message and snippet.message not in out:
            return f"the answer does not contain `{snippet.message}`:\n{out[:900]}"
        return None
    if code != 0:
        return f"does not compile:\n{out[:900]}"
    code, out = blood(path, folder, "test") if 'test "' in snippet.code else (0, "")
    if snippet.want == "trap":
        return None if code != 0 and snippet.expect in out else f"must stop with {snippet.expect}, but the answer is\n{out[:900]}"
    return f"its test fails:\n{out[:900]}" if code != 0 else None


def check(names):
    path = compiler()
    todo, skipped = [], []
    for name in names or [p for p in PAGES + OTHERS if (ROOT / p).exists()]:
        found, left = snippets(ROOT / name)
        todo += found
        skipped += left
    if not names:
        todo += [Snippet(p.relative_to(ROOT).as_posix(), p.read_text(encoding="utf-8"), "right") for p in sorted((ROOT / "recipes").glob("*.blood"))]
    temp = Path(tempfile.mkdtemp(prefix="blood-docs-"))
    try:
        # Everything that must be right goes into one package, so it takes one run. If that run fails, or a
        # snippet brings its own namespace, each one runs by itself and the bad ones are named.
        right = [s for s in todo if s.want == "right" and not re.search(r"^namespace ", s.code, re.M)]
        rest = [s for s in todo if s not in right]
        if right:
            package(temp / "all", {f"s{i}.blood": s.text(f"s{i}") for i, s in enumerate(right)})
            ok = blood(path, temp / "all", "check")[0] == 0 and blood(path, temp / "all", "test", "--all-reaching")[0] == 0
            if not ok:
                rest = todo
        with ThreadPoolExecutor(max(2, (os.cpu_count() or 4) + 2)) as pool:
            results = list(pool.map(lambda n: (n[1], one(path, temp / f"p{n[0]}", n[1])), enumerate(rest)))
    finally:
        shutil.rmtree(temp, ignore_errors=True)
    bad = [(s, why) for s, why in results if why]
    for s, why in bad:
        print(f"\nFAIL {s.where}\n{s.code.split(CONTEXT_LETS)[-1].strip()}\n--> {why}")
    kinds = {k: sum(s.want == k for s in todo) for k in ("right", "error", "trap")}
    print(f"\nblood {VERSION}: {len(todo)} pieces of code checked: {kinds['right']} compile and pass, {kinds['error']} refused as stated, "
          f"{kinds['trap']} trap as stated. {len(bad)} wrong. {len(skipped)} not checked here.")
    for s in skipped:
        print("  not checked:", s)
    return not bad


def tokens(text):
    """An estimate from words and marks. Against the o200k tokenizer it was within 12% on every page."""
    n = 0
    for part in re.findall(r"[A-Za-z]+|\d+|\s+|[^\sA-Za-z\d]+", text):
        if part.isspace():
            n += part.count("\n") > 0
        elif part[0].isalpha():
            n += 1 + (len(part) - 1) // 7
        elif part[0].isdigit():
            n += (len(part) + 2) // 3
        else:
            n += (len(part) + 1) // 2
    return round(n * 0.92)


def title(path):
    """The first line of text below the heading: what the page answers."""
    lines = (ROOT / path).read_text(encoding="utf-8").splitlines()
    return next(l for l in lines[1:] if l.strip() and not l.startswith(("<", "#", "-", "name:", "description:")))


def summary(skill):
    """What a skill is for, from its own description."""
    return re.search(r"^description: (.*?\.) ", (ROOT / skill).read_text(encoding="utf-8"), re.M)[1]


def make(only_check):
    pages = [p for p in PAGES if (ROOT / p).exists()]
    agents = (ROOT / "AGENTS.md").read_text(encoding="utf-8")

    def count(m):
        size = tokens((ROOT / m[1]).read_text(encoding="utf-8"))
        return f"`{m[1]}` | {max(1, round(size / 100)) / 10:.1f}k |"

    agents = re.sub(r"`([\w./-]+\.md)` \| [\d.]*k? ?\|", count, agents)
    made = {"AGENTS.md": agents}
    index = f"# blood-anything\n\n> Port one pure function to the Blood language (version {VERSION}) and prove it gives the same answers as the original.\n\n## Docs\n\n"
    index += "".join(f"- [{p}]({p}): {title(p)}\n" for p in pages)
    index += "\n## Skills\n\n" + "".join(f"- [{p}]({p}): {summary(p)}\n" for p in SKILLS)
    made["llms.txt"] = index + "\n## Everything in one file\n\n- [llms-full.txt](llms-full.txt)\n"
    text = lambda p: made.get(p) or (ROOT / p).read_text(encoding="utf-8")
    body = "\n".join(f"<!-- {p} -->\n\n{text(p).strip()}\n" for p in pages)
    made["llms-full.txt"] = re.sub(r"<!-- check .*? -->\n", "", body)
    stale = [p for p, t in made.items() if not (ROOT / p).exists() or (ROOT / p).read_text(encoding="utf-8") != t]
    if only_check:
        print("out of date: " + ", ".join(stale) if stale else "llms.txt, llms-full.txt and the token counts are up to date")
        return not stale
    for p in stale:
        (ROOT / p).write_text(made[p], encoding="utf-8", newline="\n")
    for p in pages + ["llms-full.txt"]:
        print(f"{tokens((ROOT / p).read_text(encoding='utf-8')):6} tokens  {p}")
    return True


if __name__ == "__main__":
    match sys.argv[1:]:
        case ["check", *names]:
            good = check(names)
        case ["make"]:
            good = make(False)
        case ["make", "--check"]:
            good = make(True)
        case _:
            raise SystemExit(__doc__)
    sys.exit(0 if good else 1)
