# From Python to Blood

Answers: you have this in Python, write that in Blood. Blood 0.0.19. General steps: [porting.md](porting.md).
Names in cells: `x y: f64`, `n k: u64`, `i j: i64`, `w: u32`, `c: u8`, `b: bool`, `s t: str`, `v: Vec<u64>`, `fs: Vec<f64>`, `names: Vec<str>`, `o: Option<u64>`, `m: Map<str, u64>`, `ps: Vec<P>`.

<!-- check right=2 -->
| Python | Blood |
|---|---|
| `int` | `i64`; check that no step leaves its range |
| `a // b`, `a % b` (integers) | `i.div_floor(j)`, `i.rem_floor(j)`; for unsigned `n / k`, `n % k` |
| `a / b` (integers) | `i.to_f64() / j.to_f64()` |
| `n ** 2`, `x ** y` | `n * n`, `x.pow(y)` |
| `int(x)`, `round(x)` | `x.to_i64()`, `x.round_ties_even().to_i64()` |
| `max(a, b)`, `min(a, b)` on floats | `if y > x { y } else { x }`, `if y < x { y } else { x }` |
| `len(s)`, `len(xs)` | `s.char_count()` (`s.len()` when ASCII), `v.len()` |
| `xs[-1]`, `xs[1:3]` | `v[v.len() - 1]`, `v[1..std.num.min(v.len(), 3)]` |
| `xs.append(a)`, `xs + ys` | `v.push(n)`, `let q = v.clone(); q.append_copy(v)` |
| `[f(a) for a in xs if a > 1]` | `[a * 2 for a in v if a > 1]` |
| `sorted(xs)`, `sorted(xs, key=lambda a: -a.x)` | `let q = v.clone(); q.sort()`, `ps.sort_by { a, b => b.x.cmp(a.x) }` |
| `for i, a in enumerate(xs)` | `for q in 0..v.len() { show("${v[q]}") }` |
| `for a, b in zip(xs, ys)` | `for q in 0..std.num.min(v.len(), fs.len()) { fs[q] += v[q].to_f64() }` |
| `a in xs`, `any(..)`, `all(..)` | `v.contains(2)`, `v.any { a => a > 1 }`, `v.all { a => a > 1 }` |
| `d.get(k, 0)`, `d[k] = v`, `k in d` | `m.get(s) ?? 0`, `m.insert(s.clone(), 1)`, `m.contains(s)` |
| `del d[k]`, `d.items()` | `m.shift_remove(s)`, `for (a, z) in m.entries() { show(a) }` |
| `x is None`, `a or b` for a missing value | `o is .None`, `o ?? 0` |
| `s.strip()` | `s.trim()` for ASCII, else `py_strip(s)` from the recipe |
| `s.split(",")`, `s.split()` | `s.split(",")`, `s.split_whitespace()` (ASCII only) |
| `",".join(xs)`, `s * 3`, `s.replace(a, b)` | `std.text.join(names, ",")`, `s.repeat(3)`, `s.replace("a", "b")` |
| `s.upper()`, `s.lower()` | `s.upper()`, `s.lower()`; one letter to one letter, so `ß` stays `ß` |
| `s.isdigit()` for ASCII | `for a in 0..s.len() { show("${std.text.is_ascii_digit(s.byte(a))}") }` |
| `f"{x:.2f}"` (NaN is `nan`, Blood writes `NaN`), `f"{n:04d}"`, `f"{s:>5}"` | `std.text.fmt_f64_fixed_ties_even(x, 2)`, `t.push_u64_pad_start(n, 4, std.text.Char('0'))`, `t.push_pad_start(s, 5, std.text.Char(' '))` |
| `float(s)`, `int(s)` | `std.num.parse_f64(s) ?? 0.0`, `std.num.parse_i64(s) ?? 0`; Python also takes spaces around and `_` between digits |
| `raise ValueError` | return a value the signature can hold; see `max_refused` |

**NaN and infinities:** `int(x)` raises in Python, while `to_i64()` gives 0 or clamps, so test first. `f"{x:.2f}"` writes `nan`, Blood's function `NaN`: handle it before the call.

`and`/`or` return one of their operands, and `0`, `""`, `[]`, `None` count as false: write the comparison out. `True + 1` is `2`: `if b { 1 } else { 0 }`. `f"{b}"` writes `True`, Blood writes `true`.

## Helpers to copy

```blood
/// Python: a % b for floats. For integers use `i.rem_floor(j)` and `i.div_floor(j)`.
fn floor_mod(a: f64, b: f64) -> f64 {
    let m = a % b
    if m == 0.0 { m.copysign(b) } else if (m < 0.0) != (b < 0.0) { m + b } else { m }
}

/// Python: round(x, d), d from 0 to 18.
fn round_to(x: f64, d: u64) -> f64 { std.num.parse_f64(std.text.fmt_f64_fixed_ties_even(x, d)) ?? x }

/// Python 3.12 and later: sum() of floats corrects its rounding. Older versions add plainly.
fn py_sum(xs: [f64]) -> f64 {
    let sum: f64 = 0.0
    let lost: f64 = 0.0
    for x in xs {
        let t = sum + x
        lost += if sum.abs() >= x.abs() { (sum - t) + x } else { (x - t) + sum }
        sum = t
    }
    if lost != 0.0 && lost.is_finite() { sum + lost } else { sum }
}

test "helpers" {
    assert floor_mod(-5.0, 3.0) == 1.0 && floor_mod(5.0, -3.0) == -1.0
    assert round_to(2.675, 2) == 2.67 && round_to(0.125, 2) == 0.12
    let tenths: Vec<f64> = Vec.filled(10, 0.1)
    assert py_sum(tenths) == 1.0
}
```
