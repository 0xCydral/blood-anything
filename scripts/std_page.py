#!/usr/bin/env python3
"""Writes docs/llm/std.md from the compiler's own list of signatures, so that no signature is typed by hand.

  scripts/std_page.py           needs Blood 0.0.19 ($BLOOD or `blood`)
"""
import os
import re
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
PAGE = ROOT / "docs/llm/std.md"
# Per task: a heading, notes that no signature shows, and the names in the order they are printed.
GROUPS = [
    ("Whole numbers (`std.u64`, the same in every integer type)", [
        "Most exist in `u8 u16 u32 i8 i16 i32 i64` too. `n.checked_add(k) ?? 0`. `std.u64.MAX`, `std.i64.MIN`. No `pow`, `abs_diff`, `is_multiple_of`.",
        "`to_*` never fails: it cuts bits between integers, and clamps from floats.",
    ], ["std.u64." + n for n in "checked_add checked_sub checked_mul checked_div checked_rem saturating_add saturating_sub saturating_mul wrapping_add wrapping_sub wrapping_mul rotate_left rotate_right leading_zeros trailing_zeros popcount swap_bytes mul_hi isqrt to_f64 to_i64 to_u32 to_u8".split()]
        + ["std.i64." + n for n in "abs unsigned_abs div_floor rem_floor to_u64 to_i32".split()] + ["std.num.min", "std.num.max", "std.num.clamp"]),
    ("Floats (`std.f64`, also `std.f32`)", [
        "Constants: `std.f64.NAN INFINITY NEG_INFINITY MAX MIN EPSILON PI E TAU`.",
        "`min`/`max` ignore a NaN; `minimum`/`maximum` return it and order `-0.0` below `0.0`. `round`: ties away from zero.",
    ], ["std.f64." + n for n in "abs floor ceil trunc round round_ties_even fract sqrt cbrt pow exp exp2 expm1 ln log2 log10 log1p sin cos tan asin acos atan atan2 sinh cosh tanh hypot min max minimum maximum clamp copysign signum rem_euclid fma is_nan is_finite is_infinite to_bits from_bits to_f32 to_i64 to_u64 to_i32 to_u32".split()]),
    ("Text to number", ["No spaces, no `_`. `+5`, `.5`, `5.`, `1e5`, `nan`, `inf`, `infinity` in any case are read; `1e999` is `inf`."],
        ["std.num." + n for n in "parse_f64 parse_i64 parse_u64 parse_i32 parse_u32 parse_u64_radix".split()]),
    ("Number to text", ["`\"$x\"` is the shortest text that reads back. `decimals` above 18 becomes 18. Float text of other languages: `recipes/float_text.blood`."],
        ["std.text." + n for n in "show fmt_f64_fixed fmt_f64_fixed_ties_even fmt_f64_sci fmt_hex_u64 fmt_hex_u64_upper push_u64 push_i64 push_u64_pad_start push_f64_shortest push_f64_shortest_compact".split()]),
    ("Text", [
        "Call them as methods: `s.trim()`. A function that `fails { NotFound }`: `s.find(t) ?? s.len()`. `s[a..b]` is a part, `s.byte(i)` a byte.",
        "`trim`, `split_whitespace` know only ASCII spaces. `upper`, `lower` map one letter to one letter. Comparing (`<`, `cmp`) goes by bytes.",
        "On a part of a local, copy first: `s[a..b].clone().replace(\"x\", \"\")`. Otherwise the result counts as borrowed (`view_escapes`).",
    ], ["std.text." + n for n in "len is_empty byte char_count chars char_indices starts_with ends_with contains count find find_from rfind strip_prefix strip_suffix trim trim_start trim_end split splitn split_once rsplit_once split_whitespace lines join replace repeat upper lower ascii_upper_str ascii_lower_str eq_ignore_ascii_case cmp push push_byte push_char push_scalar push_pad_start push_pad_end clear with_capacity is_char_boundary floor_char_boundary get_view from_scalar from_utf8_lossy from_utf8_slice".split()]),
    ("One character", ["`c` from `s.chars()` is a `std.text.Char`; `let q: u32 = c` gives the number. From a number: `std.text.Char(q)` traps when invalid, `s.push_scalar(q)` does not need it."],
        ["std.text." + n for n in "is_ascii_digit is_ascii_alpha is_ascii_alnum is_ascii_space is_ascii_upper is_ascii_lower ascii_lower ascii_upper is_alphabetic is_alphanumeric is_whitespace lower_char upper_char".split()]),
    ("Lists (`Vec<T>`)", [
        "`[]`, `[1, 2]`, `[f(a) for a in v if a > 1]`. `v[i]`, `v[a..b]` trap outside the list. `==` compares item by item.",
        "`sort`, `sort_by`, `sort_by_key` are stable. Closures: `v.sort_by { a, b => b.x.cmp(a.x).then(a.name.cmp(b.name)) }`.",
    ], ["std.Vec." + n for n in "new with_capacity filled from_fn len is_empty push pop try_pop insert remove try_remove swap_remove swap clear truncate append_move append_copy append_cloned get get_cloned get_view contains index_of find find_index binary_search any all count map filter fold for_each retain dedup reverse sort sort_unstable sort_by sort_by_key slice view_of reserve".split()]),
    ("Slices (`[T]`)", ["What a list parameter is. For `map`, `filter`, `fold`, `contains`: `xs.to_vec()` first, or a loop."],
        ["std.slice." + n for n in "len is_empty to_vec any all find_index partition_point binary_search_by swap sort sort_by fill copy_from eq cmp".split()]),
    ("Maps", [
        "`let m: Map<str, f64> = Map.new()`. Add up: `m.insert(k.clone(), (m.get(k) ?? 0.0) + x)`. Walk: `for (k, v) in m.entries()`.",
        "`ensure(k, x)` puts `x` there when `k` is missing and returns the index for `values_view_mut()`. Order is that of first insertion. `remove` moves the last entry into the gap, `shift_remove` keeps the order.",
    ], ["std.Map." + n for n in "new with_capacity insert get get_cloned get_view contains remove shift_remove len is_empty clear keys values entries keys_view values_view for_each modify ensure push_entry".split()]
        + ["std.Set." + n for n in "new insert contains remove shift_remove len items items_view".split()]),
    ("Options, results, order", ["`o ?? d`, `o is .Some(q)`, `let .Some(q) = o else { return }`, `(try f()).ok()`. `a.cmp(b)` works on numbers, floats, `str` and types with `@derive(Ord)`, and gives `.Less`, `.Equal` or `.Greater`; chain with `.then(..)`."],
        ["std.Option." + n for n in "is_some is_none unwrap_or map and_then filter ok_or take".split()] + ["std.Result." + n for n in "is_ok is_err ok err unwrap_or map".split()]
        + ["std.Ordering.reverse", "std.Ordering.then", "std.mem.take", "std.mem.replace", "std.mem.swap"]),
    ("Bytes", ["`let b: [u8] = s` views the bytes of a text. Build with `Vec<u8>`: `out.push(c)`, then `out.into_str() ?? \"\"`."],
        ["std.Vec.push_str", "std.Vec.push_bytes", "std.Vec.into_str", "std.Vec.to_str", "std.text.from_hex", "std.text.to_hex"]),
    ("SIMD", ["Lanes: `f64x4 f32x8 u8x32 u64x4 i32x8` and others. `+ - *` work on `simd<f64, 4>`."],
        ["std.simd.f64x4." + n for n in "splat load_slice store_slice".split()]),
]


def main():
    blood = os.environ.get("BLOOD", "blood")
    with tempfile.TemporaryDirectory() as d:
        Path(d, "package.blood").write_text('Package { name: "doc" }\n')
        Path(d, "a.blood").write_text("namespace doc\n")
        text = subprocess.run([blood, "map", "--sig", "std.*"], cwd=d, capture_output=True, text=True).stdout
    known = {}
    for line in text.splitlines():
        m = re.match(r"\s+pub fn (\S+?)(<.*?>)?\((.*)$", line)
        if m:
            known.setdefault(m[1], line.strip()[7:])
    out = ["# The standard library a port needs", "",
           "Answers: which std function exists, and its exact signature. Blood 0.0.19. Made by `scripts/std_page.py` from the compiler's own list.", "",
           "- Under `std.text:` the line `trim(s: str) -> str` is `std.text.trim(s)`, or as a method `s.trim()`; the same for `Vec`, `Map`, numbers. Std names need the full path, except `Vec Map Set Option Result Box Ordering`.",
           "- `mut v` as the first parameter: `v.f(..)` changes `v`. `fails { NotFound }`: write `?` or `?? default`. A parameter without `mut` or `move` only reads.",
           "- `|T| -> U` is a closure: `v.map { a => a + 1 }`. `[T: std.Eq]` means the item type must derive it.",
           "- **Not listed? Search by name:** `blood map --sig 'std.*round*'`, then `blood show --docs std.f64.round`. Needs a package folder. **Not `DIR/port`**, where it leaves a cache that `build` refuses: `blood new /tmp/look && cd /tmp/look`, and run it there.", ""]
    missing = []
    for title, notes, names in GROUPS:
        out += [f"## {title}", ""] + [f"- {n}" for n in notes] + ["", "```text"]
        owner = ""
        for name in names:
            if name not in known:
                missing.append(name)
                continue
            sig = known[name].split(" = @intrinsic")[0].split(" requires ")
            owner_now = name.rpartition(".")[0]
            line = name.rpartition(".")[2] + re.sub(r"^[\w.]+", "", sig[0].rstrip(" {"))
            for a, b in [("std.Vec<", "Vec<"), ("std.Map<", "Map<"), ("std.Set<", "Set<"), ("std.Option<", "Option<"), ("std.Result<", "Result<"), ("std.NotFound", "NotFound"),
                         ("std.Ordering", "Ordering"), (" + ?Discard", ""), (": ?Discard", ""), (" from { f }", ""), (" from { key }", ""), ("std.Overflow", "Overflow"), ("std.Malformed", "Malformed")]:
                line = line.replace(a, b)
            if len(sig) > 1 and "{" not in sig[1]:
                line += f"   traps unless {sig[1]}"
            # The owner is printed once, above its functions.
            if owner_now != owner:
                owner = owner_now
                out.append(f"{owner}:")
            out.append("  " + line)
        out += ["```", ""]
    if missing:
        sys.exit("the compiler does not know: " + " ".join(missing))
    PAGE.write_text("\n".join(out).rstrip() + "\n", encoding="utf-8", newline="\n")
    print(f"{sum(len(g[2]) for g in GROUPS)} signatures in {PAGE.relative_to(ROOT)}")


if __name__ == "__main__":
    main()
