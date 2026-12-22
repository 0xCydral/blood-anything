# From JavaScript to Blood

Answers: you have this in JavaScript, write that in Blood. Blood 0.0.19. General steps: [porting.md](porting.md).
Names in cells: `x y: f64`, `n k: u64`, `i j: i64`, `w: u32`, `c: u8`, `b: bool`, `s t: str`, `v: Vec<u64>`, `fs: Vec<f64>`, `names: Vec<str>`, `o: Option<u64>`, `m: Map<str, u64>`, `ps: Vec<P>`.

<!-- check right=2 -->
| JavaScript | Blood |
|---|---|
| `number` | `f64`; an index or count is `u64` after `x.to_u64()` |
| `a % b`, `Math.trunc(x)`, `Math.floor(x)` | `x % y`, `x.trunc()`, `x.floor()` |
| `Math.max(a, b)`, `Math.min(a, b)` | `std.f64.maximum(x, y)`, `std.f64.minimum(x, y)` |
| `Math.sign(x)` | `if x > 0.0 { 1.0 } else if x < 0.0 { -1.0 } else { x }` |
| `Math.sqrt(x)`, `x ** 2` | `x.sqrt()`, `x.pow(2.0)` |
| `a << 3`, `a >> 3` on int32 values | `let q: i32 = 5; q << 3; q >> 3` |
| `a >>> 3`, `Math.imul(a, b)` | `w >> 3`, `w.wrapping_mul(7)` |
| `a === b` on text or numbers | `s == t`, `x == y` |
| `a ?? b` | `o ?? 0` |
| `a \|\| b` on a number | `if x != 0.0 && !x.is_nan() { x } else { y }` |
| `s.length` | bytes: `s.len()`; UTF-16 units: `let q: u64 = 0; for a in s.chars() { q += if a > 0xffff { 2 } else { 1 } }` |
| `s.charCodeAt(i)` for ASCII, `s.slice(1, 3)` | `s.byte(0)`, `s[1..std.num.min(s.len(), 3)]` |
| `` `${n} items` `` | `"$n items"`; an `f64` needs `js_string(x)` from the recipe |
| `x.toFixed(2)` | `std.text.fmt_f64_fixed(x, 2)`; from 1e21 on it is `js_string(x)`, and `-0` gives `0.00` |
| `xs.map(f)`, `xs.filter(f)`, `xs.reduce(f, 0)` | `v.map { a => a + 1 }`, `v.filter { a => a > 1 }`, `v.fold(0u64) { sum, a => sum + a }` |
| `xs.sort((a, b) => a - b)` | `fs.sort_by { a, b => a.cmp(b) }` |
| `xs.sort()` | sorts as text: `let q = [ "$a" for a in v]; q.sort()` |
| `xs[NaN]++`, `xs[-1] = a` | JavaScript changes no element; `std.f64.NAN.to_u64()` is 0, so test first: `if x >= 0.0 && x < 3.0 { v[x.to_u64()] += 1 }` |
| `xs.indexOf(a)`, `xs.includes(a)` | `v.find_index { a => a == 2 }`, `v.contains(2)` |
| `obj[k]`, `Map` | `m.get(s) ?? 0`; removal: `m.shift_remove(s)` |

Object keys that look like whole numbers come first, in rising order; a `Map` has no such rule. `Number("")` is 0. Text with characters above U+FFFF: `a < b` and `sort()` need `js_cmp`, `trim()` needs `js_trim`. `toLowerCase()` is `s.lower()` except for `İ`; `toUpperCase()` turns `ß` into `SS`, Blood does not.

## Helpers to copy

```blood
/// JavaScript: Math.round
fn js_round(x: f64) -> f64 {
    let f = x.floor()
    (if x - f >= 0.5 { f + 1.0 } else { f }).copysign(x)
}

/// JavaScript: x | 0. Use `.to_u32()` on the result for x >>> 0.
fn to_int32(x: f64) -> i32 {
    if !x.is_finite() { return 0 }
    (x.trunc() % 4294967296.0).to_i64().to_i32()
}

test "helpers" {
    assert js_round(-2.5) == -2.0 && js_round(2.5) == 3.0
    assert to_int32(4294967295.0) == -1 && to_int32(1e20) == 1661992960
}
```
