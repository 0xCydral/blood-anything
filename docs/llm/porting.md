# Porting a function to Blood

Answers: how to move one function from Python, JavaScript, Lua, Rust, C or Go to Blood so that `gate` says PASS. Blood 0.0.19.

Names in table cells are those of [blood.md](blood.md): `x y: f64`, `n k: u64`, `i j: i64`, `w: u32`, `s t: str`, `v: Vec<u64>`, `fs: Vec<f64>`.

## Steps

1. **Choose one pure function:** its answer depends only on its arguments. No files, clock, random numbers, network or global state. If it has some, pass them in as arguments or leave that part outside.
2. `blood-anything -C DIR init NAME '(a: u64, xs: [f64]) -> f64'`. Types: `u8`..`u64`, `i8`..`i64`, `f32`, `f64`, `bool`, `str`, `[T]`, `T?`, and records in `"records"`.
3. Put the original behind the line protocol (below) and name its command and files in `blood-anything.json`.
4. Set `"domain"`: the inputs the real program can send, not smaller. Without limits the tool also tries NaN, infinities, the largest integers, empty lists, `\u0000`, emoji.
5. **Write `inputs.jsonl`:** one list of arguments per line, for every branch, every exit and every rounding tie. Random inputs almost never hit a tie such as `0.125` with two decimals, a magic word or an exact limit.
6. `record`. Then never edit `cases.jsonl`.
7. Write `port/src/port.blood` and one or more tests in `port/src/port_tests.blood`. Leave `port/package.blood` alone.
8. `build` until it compiles, `diff` until all recorded inputs agree, `fuzz --count 20000`, `gate`.

**The port must give an answer for every input in the domain.** A trap counts as a wrong answer. An input the original refuses is not compared; allow such inputs with `"max_refused"`.

**No recursion:** `gate` refuses a port that calls itself, directly or in a circle, because running out of stack ends the whole process. Use a loop with a `Vec` as the stack. `"recursion_stack_kb": 64` or more in `blood-anything.json` allows it, and every caller must then provide that stack.

**PASS means "the same as the original", not "correct".** Port its mistakes too, and report them.

**Do not** change the original or the recording, narrow the domain to hide a difference, set a tolerance to hide one you do not understand, or write recorded answers into the port. `gate` refuses most of these.

**The port calls you:** `[T]` arrives as a slice, `T?` as `Option<T>`, a record as a struct you define with the same name and fields, all `pub`. **A result `[T]` in the signature is a `Vec<T>` in Blood**, `T?` an `Option<T>`. No `fails`, no `needs`.

```blood
pub struct Item { pub name: str, pub price: f64, pub tag: Option<str> }
pub struct Best { pub index: Option<u32>, pub names: Vec<str> }

/// "signature": "(items: [Item], limit: f64) -> Best"
pub fn best(items: [Item], limit: f64) -> Best {
    let names: Vec<str> = []
    let index: Option<u32> = .None
    let top: f64 = 0.0
    for i in 0..items.len() {
        let item = items[i]
        if item.price > limit || item.tag is .None { continue }
        if index is .None || item.price > top {
            top = item.price
            index = .Some(i.to_u32())
        }
        names.push(item.name.clone())
    }
    Best { index, names }
}
```

**Settings** in `blood-anything.json`, with their defaults:

| Setting | Meaning |
|---|---|
| `domain` | limits per argument or `argument.field`: `min`, `max`, `max_len`, `finite` |
| `floats` | `"exact"`: the same bits, `-0.0` differs from `0.0`, any NaN equals any NaN. Or `{"relative": 1e-12}` |
| `min_speedup` 1.3 | how many times faster than the original the port must be, packing of the data included |
| `cases` 300, `held_out` 2000 | recorded inputs, and fresh inputs in `gate` |
| `max_refused` 0, `timeout_seconds` 10, `recursion_stack_kb` none | inputs the original may refuse; limit per answer; see above |

Expected values belong in `port_tests.blood`. `gate` counts recorded answers written in the other files of the port, inline `test` blocks included, and tolerates 3; some are chance hits such as `5e-324`. The library is built without `*_tests.blood`, so a helper that the port calls must not live there. Each `fuzz` and `gate` picks a new seed and prints it; `--seed N` repeats one.

## The line protocol of the original

One JSON object per line in, one per line out, flushed. `{"args":[..]}` gives `{"ok":VALUE}` or `{"err":"why"}`. `{"bench":[[..],[..]],"reps":N}` gives `{"ns":T}`: the time for all cases N times, without JSON. NaN and infinities travel as `"NaN"`, `"Infinity"`, `"-Infinity"` in both directions. A complete Python original: `examples/basket/original.py` (`blood-anything guide original_py`). In Node:

```js
const num = x => typeof x === "string" ? Number(x) : x;           // an f64 argument
const out = x => Number.isFinite(x) ? x : String(x);              // an f64 answer
require("readline").createInterface({ input: process.stdin }).on("line", line => {
  const q = JSON.parse(line), run = a => area(num(a[0]), num(a[1]));
  if (!q.bench) return console.log(JSON.stringify({ ok: out(run(q.args)) }));
  const start = process.hrtime.bigint();
  for (let r = 0; r < q.reps; r++) for (const a of q.bench) run(a);
  console.log(JSON.stringify({ ns: Number(process.hrtime.bigint() - start) }));
});
```

`JSON.stringify(-0)` is `0`. If the answer can be `-0`, write the text `-0.0` into the line yourself, or the port must return `0.0` there. JavaScript numbers lose digits of `u64` and `i64` above 2^53: use `f64` or 32-bit types in the signature.

## Rules that decide most ports

| Trap | Rule |
|---|---|
| Integer size | Blood stops on overflow. Decide per operation: could it overflow for an input in the domain? Then widen (`i64`), `wrapping_*` (C unsigned, Go, hashes) or `saturating_*`. |
| Unsigned minus | `n - 1` traps at 0. Compare first, or compute in `i64`. |
| Order of float operations | Keep it exactly: same order of additions, same parentheses, start the sum with the same value. `a / 100 * b` is not `a * b / 100`. |
| `x * 1.1` | Keep the constant as written. Do not fold constants by hand. |
| Integer to float | `n.to_f64()` rounds above 2^53, as other languages do. |
| NaN | Every comparison with NaN is false. `if x > 0` and `if !(x <= 0)` differ. Keep the form of the original. |
| `max`, `min` | Languages disagree about NaN and `-0.0`. See the table. |
| Rounding | Languages disagree about ties. See the table. |
| Sorting | Blood's sorts are stable. When the original's is not (C `qsort`, Go `sort.Slice`, Lua `table.sort`), equal items have no fixed order: add a tie-breaker to both or compare another output. |
| Map order | Blood keeps insertion order. Rust's `HashMap`, Go maps and Lua's `pairs` have none: the original must sort. |
| Text length | Blood counts bytes. Python counts characters, JavaScript UTF-16 units. |
| Shared lists | Assigning a list shares it in Python, JS, Lua and Go. If the original then changes one of them, copy that visibly. |

## Same or different

| | Python | JavaScript | Lua 5.1 / LuaJIT | Rust | C | Go |
|---|---|---|---|---|---|---|
| Integer overflow | never | numbers are `f64` | numbers are `f64` | panic or wrap | unsigned wraps | wraps |
| `/` on integers | float | float | float | toward 0 | toward 0 | toward 0 |
| `%` below zero | sign of the right | sign of the left | sign of the right | left | left | left |
| Round half | `round`: even | `Math.round`: up | none | away from 0 | `round`: away, `rint`: even | away |
| `max(NaN, 1)` | first unless second is greater | NaN | LuaJIT 1, Lua 5.1 NaN | 1 | `fmax`: 1 | NaN |
| Two decimals | ties to even | ties away | ties to even | ties to even | ties to even | ties to even |
| Float as text | `1.0 1e+16 1e-05 nan inf` | `1 10000000000000000 0.00001 NaN Infinity` | `%.14g` | `{}`: never `e`, `{:?}`: as Blood | by format | `1 1e+16 1e-05 NaN +Inf` |

## Number helpers to copy

```blood
/// Python: a % b for floats. For integers use `i.rem_floor(j)` and `i.div_floor(j)`.
fn floor_mod(a: f64, b: f64) -> f64 {
    let m = a % b
    if m == 0.0 { m.copysign(b) } else if (m < 0.0) != (b < 0.0) { m + b } else { m }
}

/// Lua 5.1 and LuaJIT: a % b
fn lua_mod(a: f64, b: f64) -> f64 { a - (a / b).floor() * b }

/// Python: round(x, d), d from 0 to 18.
fn round_to(x: f64, d: u64) -> f64 { std.num.parse_f64(std.text.fmt_f64_fixed_ties_even(x, d)) ?? x }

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
    assert lua_mod(5.3, 0.1) == 0.099999999999999645 && lua_mod(5.0, std.f64.INFINITY).is_nan()
    assert round_to(2.675, 2) == 2.67 && round_to(0.125, 2) == 0.12
    assert js_round(-2.5) == -2.0 && js_round(2.5) == 3.0
    assert to_int32(4294967295.0) == -1 && to_int32(1e20) == 1661992960
    let tenths: Vec<f64> = Vec.filled(10, 0.1)
    assert py_sum(tenths) == 1.0
}
```

**Text beyond ASCII:** copy `recipes/text_rules.blood` (`blood-anything guide text_rules`). It has `py_strip(s)`, `js_trim(s)`, `js_length(s)` and `js_cmp(a, b)`, the order that `<` and `sort()` use in JavaScript. `s.trim()` only removes space, tab, form feed and line ends. Python's `<`, Go's and Rust's agree with Blood's.

**Regular expressions** do not exist in std: write a loop over `s.byte(i)`.

**Floats as text:** copy `recipes/float_text.blood` into `port/src/` (`blood-anything guide float_text` prints it). It has `py_repr(x)`, `js_string(x)`, `c_g(x, 14)` for `%.14g`, `go_g(x)`, `rust_display(x)`. For a fixed number of decimals: `std.text.fmt_f64_fixed_ties_even(x, 2)` is Python, C, Lua, Rust and Go; `std.text.fmt_f64_fixed(x, 2)` rounds ties away as `toFixed` does. Both clamp at 18 decimals and write `NaN` and `inf`.

## Python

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

`and`/`or` return one of their operands, and `0`, `""`, `[]`, `None` count as false: write the comparison out. `True + 1` is `2`: `if b { 1 } else { 0 }`. `f"{b}"` writes `True`, Blood writes `true`.

## JavaScript and TypeScript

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

## Lua

<!-- check right=2 -->
| Lua | Blood |
|---|---|
| a number | `f64`; an index or count is `u64`. Lua lists start at 1, Blood's at 0 |
| `a % b`, `math.floor(x)` | `lua_mod(x, y)` above, `x.floor()` |
| `math.floor(x + 0.5)` | `(x + 0.5).floor()`; keep it, `round()` differs |
| `math.max(a, b)`, `math.min(a, b)` | LuaJIT: `if x > y { x } else { y }`, `if x < y { x } else { y }`. Lua 5.1: `if y > x { y } else { x }`, `if y < x { y } else { x }`. They differ for NaN and `-0.0` |
| `x ^ 2` | `x.pow(2.0)` |
| `#t`, `t[#t + 1] = a`, `table.remove(t)` | `v.len()`, `v.push(n)`, `v.try_pop()` |
| `for i, a in ipairs(t)` | `for a in v { show("$a") }`; `ipairs` stops at the first `nil` |
| `x or 0` where x may be nil | `o ?? 0`; `false or 0` is also 0 |
| `c and a or b` | `if b { x } else { y }`; takes `b` too when `a` is nil or false |
| `if x then` | `if o is .Some(q) { show("$q") }`; 0 and `""` count as true |
| `s .. t`, `#s`, `s:sub(2, 3)` | `"$s$t"`, `s.len()`, `s[1..std.num.min(s.len(), 3)]` |
| `s:byte(1)`, `s:rep(2)` | `s.byte(0)`, `s.repeat(2)` |
| `tostring(x)`, `s .. x` | `c_g(x, 14)` from the recipe, about 0.1 µs each; a count or index is faster as an integer, `"$n"` |
| `string.format("%.2f", x)` | `std.text.fmt_f64_fixed_ties_even(x, 2)` |
| `bit.band(a, b)` | `let q: i32 = 6; q & 3`; the result is a signed 32-bit number |
| a table as a record | a struct; a field that may be nil is `Option<T>` |
| `table.concat(t, ",")` | `std.text.join(names, ",")` |

## Rust

<!-- check right=2 -->
| Rust | Blood |
|---|---|
| `x as i32`, `n as u8` | `x.to_i32()`, `n.to_u8()`: the same results, clamping and cutting included |
| `a.rem_euclid(b)`, `a.div_euclid(b)`, `b > 0` | `i.rem_floor(j)`, `i.div_floor(j)` |
| `a.max(b)` on floats, `x.clamp(a, b)` | `x.max(y)`, `x.clamp(0.0, 1.0)` |
| `x.round()`, `x.powi(2)`, `x.mul_add(a, b)` | `x.round()`, `x * x`, `std.f64.fma(x, y, 1.0)`; compare `powi` above 2 |
| `n.abs_diff(k)`, `n.pow(3)` | `if n > k { n - k } else { k - n }`, `n * n * n` |
| `n.count_ones()`, `leading_zeros()` | `n.popcount()`, `n.leading_zeros()` |
| `&[T]`, `&str`, `&mut Vec<T>` | `[T]`, `str`, `mut v: Vec<T>` |
| `x?` on `Result` | `fails { E }` and `f()?`; or a `Result<T, E>` value |
| `opt.unwrap_or(0)`, `opt.map(f)` | `o ?? 0`, `if o is .Some(q) { show("$q") }` |
| `iter().sum::<f64>()` | `let q: f64 = 0.0; for a in fs { q += a }`; Rust starts at `-0.0`, seen only for an empty or all `-0.0` list |
| `iter().enumerate()`, `zip`, `rev`, `windows(2)` | an index loop: `for q in 1..v.len() { show("${v[q - 1]} ${v[q]}") }` |
| `sort_by(\|a, b\| a.partial_cmp(b).unwrap())` | `fs.sort_by { a, b => a.cmp(b) }` |
| `sort_unstable`, `dedup`, `retain` | `v.sort_unstable()`, `v.dedup()`, `v.retain { a => a > 1 }` |
| `entry(k).or_insert(0) += 1` | `m.insert(s.clone(), (m.get(s) ?? 0) + 1)` |
| `format!("{:?}", x)`, `{:.2}` | `"$x"`, `std.text.fmt_f64_fixed_ties_even(x, 2)` |

## C

<!-- check right=2 -->
| C | Blood |
|---|---|
| `int`, `unsigned`, `size_t`, `char` | `i32`, `u32`, `u64`, `u8` (or `i8`: `char` is signed on x86) |
| arithmetic on `uint8_t`, `short` | is done in 32 bits: `let q = (c.to_i32() * 3 - 200) / 2` |
| `unsigned` arithmetic | `w.wrapping_mul(31).wrapping_add(7)`, or `@overflow(wrap)` on the function |
| `(int)x` | `x.to_i32()`; C is undefined out of range |
| `a << n`, `a >> n` | `w << 3`, `w >> 3`; Blood traps where C is undefined |
| `(h << 13) \| (h >> 19)` | `w.rotate_left(13)`, or as written: `(w << 13) \| (w >> 19)` |
| `(int8_t)c < 0`, `(int)c` for a byte | `c >= 128`, `c.to_i32()`; signed bytes: `c.to_i8().to_i32()` |
| `h -= i` with `size_t i`, `uint32_t h` | `w = w.wrapping_sub(n.to_u32())`: only the low bits matter |
| `round`, `rint`, `fmod`, `fmax` | `x.round()`, `x.round_ties_even()`, `x % y`, `x.max(y)` |
| `~a`, `!a`, `a ? b : c` | `~w`, `w == 0`, `if b { x } else { y }` |
| `(n & 1) == 0` | `n & 1 == 0`; without the parentheses C means something else |
| `for (i = n; i-- > 0;)` | `let q = v.len(); while q > 0 { q -= 1; show("${v[q]}") }` |
| `struct` by pointer, out parameter | `mut p: P`, or return a struct or tuple |
| `strlen`, `s[i]`, `memcmp` | `s.len()`, `s.byte(0)`, `s.cmp(t)`; there is no final zero byte, so check the length |
| `goto done`, `return -1` | a function with `return`; the same number, or `Option` |
| `printf("%g", x)` | `c_g(x, 6)` from the recipe |

## Go

<!-- check right=2 -->
| Go | Blood |
|---|---|
| `int`, `byte`, `rune` | `i64`, `u8`, `u32` |
| integer arithmetic | wraps: `i.wrapping_mul(j)`, `i.wrapping_add(j)` where it can overflow |
| `a << n` | gives 0 from the width on: `if k < 64 { n << k } else { 0 }` |
| `int(x)` | `x.to_i64()`; Go does not define it out of range |
| `math.Max(a, b)`, `math.Round(x)` | `std.f64.maximum(x, y)`, `x.round()` |
| `x*y + z` on arm64 | may be fused there; record on amd64 |
| `for i, a := range xs` | `for q in 0..v.len() { show("${v[q]}") }` |
| `for i, r := range s` | `for q in s.char_indices() { let at: u64 = q.0; let r: u32 = q.1; show("$at $r") }` |
| `len(s)`, `s[i]`, `s[a:b]` | `s.len()`, `s.byte(0)`, `s[0..1]` |
| `append(xs, a)` | `v.push(n)`; look for a second slice on the same array |
| `v, ok := m[k]`, `m[k]++` | `m.get_cloned(s) is .Some(_)`, `m.insert(s.clone(), (m.get(s) ?? 0) + 1)` |
| `T, error` | `fails { E }` inside the port; a value of the signature at its edge |
| `fmt.Sprint(x)`, `%.2f` | `go_g(x)` from the recipe, `std.text.fmt_f64_fixed_ties_even(x, 2)` |
| `unicode.IsLetter(r)` | `std.text.is_alphabetic` also accepts some marks and number letters such as `Ⅳ`; the same for ASCII and common letters |
| `strings.TrimSpace`, `strings.Fields` | `s.trim()`, `s.split_whitespace()` for ASCII |
| `sort.Slice` | not stable, Blood's sort is; add a tie-breaker |

## When it does not pass

| You see | Do |
|---|---|
| `rejected CODE: ...` | [errors.md](errors.md), by code |
| `trap: integer_overflow ... at port/src/port.blood:12` | that line, with the input shown |
| a wrong answer in one float digit | order of operations, `sum()`, `pow` against `x * x`, a library function |
| last digits of `sin exp ln pow` differ | other libraries round the last bit differently. If you can explain it, use `"floats": {"relative": 1e-12}` |
| a wrong last digit in text | the tie rule |
| `-0.0` against `0.0` | `copysign`, `max`, a sum that starts at `0.0` |
| `the original is not a pure function` | it uses time, chance, a cache or an unordered map |
| `the port has no current build` | run `build` after every edit |
| `speed` fails | no float-to-text in hot loops where an integer will do, fewer `.clone()`, `with_capacity`, slices instead of new text, one pass instead of two. If the original is compiled (C, Rust, Go, a JIT), the packing of lists and text costs more than the function: 1.3x is then rarely reached here. Say so, and measure an own `@export` with plain slices (embedding.md) |

## A full port: `examples/basket`

The original, 40 lines of Python with records, text, a dict, rounding and an early exit:

```python
def basket(lines, code):
    code = code.strip().upper()
    percent = 0
    if code.startswith("SAVE"):
        digits = code[4:]
        if digits and all(c in "0123456789" for c in digits) and len(digits) <= 2:
            percent = int(digits)
    sums = {}
    skipped = 0
    for line in lines:
        if line["qty"] <= 0 or not line["price"] >= 0.0:
            skipped += 1
            continue
        sums[line["sku"]] = sums.get(line["sku"], 0.0) + line["price"] * line["qty"]
        if len(sums) > 5:
            return {"total": 0.0, "skipped": skipped, "best": None, "text": "too many articles"}
    total = 0.0
    best = None
    for sku, amount in sums.items():
        total += amount
        if best is None or amount > sums[best]:
            best = sku
    total = round(total * (1 - percent / 100), 2)
    parts = [f"{sku}={amount:.2f}" for sku, amount in sorted(sums.items())]
    return {"total": total, "skipped": skipped, "best": best, "text": "; ".join(parts) + f" -> {total}"}
```

`blood-anything.json`, the part that matters:

```json
"signature": "(lines: [Line], code: str) -> Receipt",
"records": {"Line": "sku: str, price: f64, qty: i32", "Receipt": "total: f64, skipped: u32, best: str?, text: str"},
"domain": {"lines": {"max_len": 8}, "lines.sku": {"max_len": 3}, "lines.price": {"min": -10, "max": 1000000, "finite": true},
           "lines.qty": {"min": -2, "max": 1000}, "code": {"max_len": 8}}
```

`inputs.jsonl`, two of its lines: a discount with a tie-prone price, and exact ties.

```json
[[{"sku": "b", "price": 2.675, "qty": 1}, {"sku": "a", "price": 0.1, "qty": 3}], " save10 "]
[[{"sku": "a", "price": 0.125, "qty": 1}, {"sku": "b", "price": 0.375, "qty": 1}], ""]
```

`port/src/port.blood`, with `recipes/float_text.blood` copied beside it for `py_repr`:

```blood file=examples/basket/port/src/port.blood
namespace port

pub struct Line { pub sku: str, pub price: f64, pub qty: i32 }

pub struct Receipt { pub total: f64, pub skipped: u32, pub best: Option<str>, pub text: str }

/// Python's str.strip(): `trim` only knows space, tab and line ends.
priv fn strip(s: str) -> str {
    let from = s.len()
    let to: u64 = 0
    for q in s.char_indices() {
        let c: u32 = q.1
        if std.text.is_whitespace(q.1) || (c >= 28 && c <= 31) { continue }
        if from == s.len() { from = q.0 }
        to = q.0 + std.text.from_scalar(c).len()
    }
    if from < to { s[from..to].clone() } else { "" }
}

/// SAVE and one or two digits; everything else is no discount.
priv fn percent_of(code: str) -> f64 {
    let code = strip(code).upper()
    if !code.starts_with("SAVE") { return 0.0 }
    let digits: [u8] = code[4..]
    if digits.len() == 0 || digits.len() > 2 { return 0.0 }
    let n: u32 = 0
    for d in digits {
        if d < '0' || d > '9' { return 0.0 }
        n = n * 10 + (d - '0').to_u32()
    }
    n.to_f64()
}

/// Python's round(x, 2): through the exact decimal text, ties to even.
priv fn round2(x: f64) -> f64 { std.num.parse_f64(std.text.fmt_f64_fixed_ties_even(x, 2)) ?? x }

pub fn basket(lines: [Line], code: str) -> Receipt {
    let percent = percent_of(code)
    let sums: Map<str, f64> = Map.new()          // keeps the order of insertion, as a Python dict does
    let skipped: u32 = 0
    for line in lines {
        if line.qty <= 0 || !(line.price >= 0.0) {
            skipped += 1
            continue
        }
        let old = sums.get(line.sku) ?? 0.0
        sums.insert(line.sku.clone(), old + line.price * line.qty.to_f64())
        if sums.len() > 5 { return Receipt { total: 0.0, skipped, best: .None, text: "too many articles" } }
    }
    let entries = sums.entries()
    let total: f64 = 0.0
    let top: u64 = 0
    for i in 0..entries.len() {
        total += entries[i].1
        if entries[i].1 > entries[top].1 { top = i }
    }
    let best: Option<str> = if entries.len() == 0 { .None } else { .Some(entries[top].0.clone()) }
    total = round2(total * (1.0 - percent / 100.0))
    entries.sort_by { a, b => a.0.cmp(b.0) }
    let parts = ["${e.0}=${std.text.fmt_f64_fixed_ties_even(e.1, 2)}" for e in entries]
    Receipt { total, skipped, best, text: "${std.text.join(parts, "; ")} -> ${py_repr(total)}" }
}
```

```text
$ blood-anything -C examples/basket record
recorded 508 different inputs, each asked twice; the original refused 0
$ blood-anything -C examples/basket build
pass     check      `blood check` exit status: 0, 0.2 s
pass     test       `blood test` exit status: 0, 0.7 s
pass     build      `blood build bridge --emit cdylib ...` exit status: 0, 4.7 s
```

With `fmt_f64_fixed` (ties away) in place of `fmt_f64_fixed_ties_even`, `diff` says:

```text
FAIL     recorded   507 of 508 inputs give the same answer
      [[{"sku":"a","price":0.125,"qty":1},{"sku":"b","price":0.375,"qty":1}],""] -> {... "text":"a=0.13; b=0.38 -> 0.5"}, the original says {... "text":"a=0.12; b=0.38 -> 0.5"}
```

Without that line in `inputs.jsonl` the same mistake passed the recording and 3,000 fresh inputs. The finished port:

```text
$ blood-anything -C examples/basket gate
pass     recording  508 inputs, unchanged, and the original still gives the same answers; it refused 0
pass     literals   no recorded answer is written in the port
pass     sources    4 files, no way out of the port
pass     build      blood check, blood test and blood build all succeeded (blood 0.0.19 ...)
pass     recorded   508 of 508 inputs give the same answer
pass     held-out   5000 of 5000 inputs give the same answer, none of them recorded, seed 122701567239082
pass     speed      needs 1.30x, got 3.20x in at least 3 of 4 rounds (median 3.28x, 3.00x to 4.05x, 11 rounds)
pass     unchanged  the port, the original and the recording did not change during the run
...
PASS
```
