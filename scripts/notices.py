#!/usr/bin/env python3
"""Writes the licence texts of every crate that is linked into the program into THIRD-PARTY-NOTICES.md.

    python3 scripts/notices.py            write them
    python3 scripts/notices.py --check    fail when the file is out of date, or a crate has no licence text we know how to use
"""
import json
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
FILE = ROOT / "THIRD-PARTY-NOTICES.md"
MARK = "<!-- From here on written by scripts/notices.py. -->"
TARGETS = ["x86_64-unknown-linux-gnu", "x86_64-pc-windows-msvc"]
# One of these is enough for a crate, in this order. A crate with none of them needs a decision by a person.
ACCEPTED = ["MIT", "ISC", "Zlib"]


def linked(target):
    """The crates of the program on this system: normal dependencies only. Build scripts and macros run, but are not linked."""
    out = subprocess.run(["cargo", "metadata", "--locked", "--format-version", "1", "--filter-platform", target],
                         cwd=ROOT, check=True, capture_output=True, text=True, encoding="utf-8").stdout
    data = json.loads(out)
    packages = {p["id"]: p for p in data["packages"]}
    nodes = {n["id"]: n for n in data["resolve"]["nodes"]}
    root = data["resolve"]["root"]
    seen, todo = set(), [root]
    while todo:
        for dep in nodes[todo.pop()]["deps"]:
            macro = any("proc-macro" in t["kind"] for t in packages[dep["pkg"]]["targets"])
            if dep["pkg"] not in seen and not macro and any(k["kind"] is None for k in dep["dep_kinds"]):
                seen.add(dep["pkg"])
                todo.append(dep["pkg"])
    return [packages[i] for i in seen]


def notice(package):
    """The licence we use, and its text from the crate itself."""
    name = f"{package['name']} {package['version']}"
    # "A OR B" and the older "A/B" leave the choice to us. "AND" does not, and is not guessed at.
    choices = [c.strip() for c in re.split(r"\bOR\b|/", package["license"] or "")]
    chosen = next((a for a in ACCEPTED if a in choices), None)
    if not chosen:
        sys.exit(f"{name}: licence `{package['license']}` holds none of {ACCEPTED}. Look at it, then change scripts/notices.py.")
    files = sorted(f for f in Path(package["manifest_path"]).parent.iterdir() if f.is_file() and f.name.lower().startswith("licen"))
    own = [f for f in files if chosen.lower() in f.name.lower()] or ([f for f in files if f.stem.lower() == "license"] if len(choices) == 1 else [])
    text = own[0].read_text(encoding="utf-8").replace("\r\n", "\n").strip() if own else ""
    if "copyright" not in text.lower() and "permission" not in text.lower():
        sys.exit(f"{name}: no {chosen} text in the crate")
    return chosen, "\n".join(line.rstrip() for line in text.split("\n"))


def main():
    crates = {p["id"]: p for target in TARGETS for p in linked(target)}
    if not crates:
        sys.exit("no linked crates found, which cannot be right")
    groups = {}
    for p in sorted(crates.values(), key=lambda p: (p["name"], p["version"])):
        groups.setdefault(notice(p), []).append(f"[{p['name']} {p['version']}](https://crates.io/crates/{p['name']}/{p['version']})")
    parts = [MARK, "", "## Crates in the program", "",
             f"The program links these {len(crates)} crates on Linux or Windows. Where a crate offers a choice of licences, the one named here is used.",
             "It also holds parts of Rust's standard library. The packages carry its notices in `COPYRIGHT-rust-library.html`, from the compiler that built them."]
    for (chosen, text), names in groups.items():
        parts += ["", f"### {chosen}: {', '.join(names)}", "", "```text", text, "```"]
    old = FILE.read_text(encoding="utf-8")
    new = old.split(MARK)[0].rstrip() + "\n\n" + "\n".join(parts) + "\n"
    if "--check" in sys.argv:
        if new != old:
            sys.exit("THIRD-PARTY-NOTICES.md is out of date: run python3 scripts/notices.py")
        print(f"notices of {len(crates)} linked crates are there and up to date")
    elif new != old:
        FILE.write_text(new, encoding="utf-8", newline="\n")
        print(f"wrote the notices of {len(crates)} linked crates")


main()
