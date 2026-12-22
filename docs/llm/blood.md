# The Blood language for a model that has never seen it

Answers: how to write Blood that compiles. Blood 0.0.19. Every block and table row here was run through that compiler.

Blood looks like Rust and is not Rust. Read this page before you write a line. Std signatures: [std.md](std.md). Compiler
answers: [errors.md](errors.md). Porting from another language: [porting.md](porting.md).

**Names used in table cells:** `x y: f64`, `n k: u64`, `i j: i64`, `w: u32`, `c: u8`, `b: bool`, `s t: str`, `v: Vec<u64>`,
`fs: Vec<f64>`, `names: Vec<str>`, `o: Option<u64>`, `m: Map<str, u64>`, `op: Op` (an enum), `p: P` (a struct), `ps: Vec<P>`.

## Rust habit, Blood form

<!-- check wrong=1 right=2 code=3 -->
| Not this | Write this | Code |
|---|---|---|
| `let mut q: u64 = 0` | `let q: u64 = 0; q += 1` | `old_syntax` |
| `let q = 5; q == 5` | `let q: u64 = 5; q == 5` | `untyped_literal` |
| `n as f64` | `n.to_f64()` | `syntax_error` |
| `Op::Add` | `Op.Add` | `syntax_error` |
| `Some(n)` | `let q: Option<u64> = .Some(n)` | `unbound_name` |
| `show(&s)` | `show(s)` | `syntax_error` |
| `if let Some(q) = o { }` | `if o is .Some(q) { show("$q") }` | `syntax_error` |
| `o.unwrap()` | `o ?? 0` | `dot_call` |
| `for q in v.iter() { }` | `for q in v { }` | `dot_call` |
| `for q in (0..n).rev() { }` | `let q = n; while q > 0 { q -= 1 }` | `dot_call` |
| `match n { 0..=9 => 1u64, _ => 2 }` | `match n { q if q <= 9 => 1u64, _ => 2 }` | `syntax_error` |
| `s + t` | `"$s$t"` | `invalid_operator` |
| `vec![1u64, 2]` | `let q: Vec<u64> = [1, 2]` | `syntax_error` |
| `format!("{}", n)` | `"n is $n, twice is ${n * 2}"` | `syntax_error` |
| `x * 2` | `x * 2.0` | `type_mismatch` |
| `n + w` | `n + w.to_u64()` | `type_mismatch` |
| `v[j]` | `v[j.to_u64()]` | `invalid_index_type` |
| `n.min(k)` | `std.num.min(n, k)` | `dot_call` |
| `n.pow(2)` | `n * n` | `dot_call` |
| `impl P { }` | `fn P.twice(q: P) -> f64 { q.x * 2.0 }` | `syntax_error` |
| `use std.text` | `std.text.join(names, ",")` | `syntax_error` |
| `/* note */` | `// note` | `syntax_error` |
| `fn f(q: usize) { }` | `fn f(q: u64) { }` | `unbound_name` |
| `fn f(q: String) { }` | `fn f(q: str) { }` | `syntax_error` |
| `fn f(q: &[f64]) { }` | `fn f(q: [f64]) { }` | `syntax_error` |
| `panic!("no")` | `assert n > 0` | `syntax_error` |

**Blood does not have:** imports, macros, `as`, references (`&`), lifetimes, `impl Type`, `self`, `where` bounds, iterators
(`iter`, `rev`, `enumerate`, `zip`, `sum`, `collect`), `step_by`, range or slice patterns, loop labels, nested functions, closures kept in a
local when they capture, operator overloading, integer `pow`/`min`/`abs_diff` as methods, `unwrap`, `panic`, `static mut`, block
comments, declaration without a value (`let x: u64`).

## Files, names, tests

```blood
namespace shop

/// Documentation. `//` is a plain comment.
pub struct Line { pub sku: str, pub price: f64, pub qty: u64 = 1 }

const VAT: f64 = 0.19
const STEPS: [u32; 3] = [10, 50, 100]

/// `Type.name` with the type as first parameter is a method: `line.total()`.
pub fn Line.total(l: Line) -> f64 { l.price * l.qty.to_f64() * (1.0 + VAT) }

priv fn helper(n: u64) -> u64 { n + 1 }

test "a line costs price times quantity" {
    let l = Line { sku: "a", price: 100.0 }
    assert l.qty == 1 && l.total() == 119.0
    assert helper(1) == 2 && STEPS[1] == 50
}
```

- One package per `package.blood`. No imports: other namespaces by full path (`shop.Line`), std as `std.text.join`. Bare without `std.`: `Vec Option Result Map Set Box Ordering`.
- `pub` exports, `priv` hides. The order of definitions is free.
- One statement per line; `;` separates two on one line. **A `;` at the end discards nothing:** `{ n + 1; }` still has the value `n + 1`.
- The last expression is the block's value. In a function without `->` it must be `()`. Discard with `let _ = f()`.
- A line that starts with `&&`, `||`, `+ b`, `- b` (with a space) or `.method` continues the line before.
- `test "text" { assert cond }`. **A test must not have the name of a function in its namespace** (`duplicate_definition`). `?` is allowed in tests. `assert` takes one `bool` and no message.
- `dbg(expr)` prints to stderr and returns the value. See it with `blood test --show-output`.

## Types and numbers

`u8 u16 u32 u64 i8 i16 i32 i64 f32 f64 bool str`, `[T]` (borrowed slice), `[T; N]`, `Vec<T>`, `Option<T>`, `Result<T, E>`, `Map<K, V>`, `Set<T>`, `Box<T>`, `(A, B)`. No `usize`: lengths and indexes are `u64`.

- A literal takes its type from its slot. Without a slot: `let q: u64 = 5`, `5u64`, `2.0f64`. A whole number is never a float: `1.0`, not `1`.
- `'a'` is a number, not text: it fits any integer slot (`c == 'a'`). Escapes: `'\''`, `'\\'`, `'\n'`, `'\t'`, `'\0'`. ASCII only; `'é'` is refused, write 233.
- Mixed types never convert. `to_u8 .. to_u64, to_i8 .. to_i64, to_f32, to_f64` do it, **without any check**.

```blood
let big: u64 = 300
let minus: i64 = -1
let f: f64 = -1.9
assert big.to_u8() == 44                         // keeps the low bits
assert minus.to_u64() == std.u64.MAX
assert f.to_i64() == -1 && f.to_u64() == 0       // cuts toward zero, then clamps
assert std.f64.NAN.to_i64() == 0
```

**Integers stop the program** on overflow, below zero for unsigned, division by zero and a shift by the width or more, in release builds too:

<!-- check wrong=1 code=2 right=3 -->
| Traps | Trap | Instead |
|---|---|---|
| `k - n` | `integer_overflow` | `k.saturating_sub(n)` `k.wrapping_sub(n)` `k.checked_sub(n) ?? 0` |
| `std.u64.MAX * k` | `integer_overflow` | `std.u64.MAX.saturating_mul(k)` `std.u64.MAX.wrapping_mul(k)` |
| `std.i64.MIN.abs()` | `integer_overflow` | `std.i64.MIN.unsigned_abs()` |
| `n / (k - 2)` | `division_by_zero` | `n.checked_div(k - 2) ?? 0` |
| `n << (k + 62)` | `shift_out_of_bounds` | `if k < 2 { n << (k + 62) } else { 0 }` |
| `v[n]` | `bounds_check` | `v.get(n) ?? 0` |
| `v[0..n]` | `bounds_check` | `v[0..std.num.min(n, v.len())]` |

- `@overflow(wrap)` above a function makes its own `+ - *` and `+= -= *=` wrap, in every width, and masks shift counts. **It does not reach functions it calls.**
- A shift or rotate count has the type of the value, or a smaller unsigned one for `<<` and `>>`: `w << 3`, `w.rotate_left(13)`, `n >> w`.
- `/` cuts toward zero, `%` has the sign of the left side. Floor versions for signed integers: `i.div_floor(j)`, `i.rem_floor(j)`.
- Floats never trap: `1.0 / 0.0` is `inf`. `==` and `<` follow IEEE (NaN equals nothing, `-0.0 == 0.0`). `a * b + c` is not fused.
- `x.round()` sends ties away from zero, `x.round_ties_even()` to even. `floor ceil trunc abs sqrt exp ln pow(y) sin` are methods of `f64`, and so are `x.min(y)`, `x.max(y)`.
- Precedence differs from C: `n & 1 == 0` means `(n & 1) == 0`.

## Bindings, functions, ownership

Everything is one owner, many readers. There are no reference types; the parameter says what the call may do.

| Parameter | Call | The function may |
|---|---|---|
| `q: T` | `f(a)` | read it. Not change it, not keep it, not return it as its own |
| `mut q: T` | `f(mut a)`; as a method `a.f()` | change it in place, also numbers |
| `move q: T` | `f(move a)` or `f(a)` | keep it; `a` is gone |

```blood
struct Bag { items: Vec<str>, total: f64 }

fn count(b: Bag) -> u64 { b.items.len() }

fn add(mut b: Bag, name: str, price: f64) {
    b.items.push(name.clone())      // `name` is only borrowed, so a copy is stored
    b.total += price
}

fn into_items(move b: Bag) -> Vec<str> { b.items }

test "bag" {
    let b = Bag { items: [], total: 0.0 }
    add(mut b, "pen", 1.5)
    assert count(b) == 1 && b.total == 1.5
    assert into_items(move b)[0] == "pen"
}
```

- `let` is always changeable, and a second `let` of the same name shadows the first. **A parameter without `mut` is not:** copy it first, `let n = n`.
- Numbers, `bool` and `@derive(Copy)` structs copy by themselves. `str`, `Vec`, `Map` and structs holding them do not: write `.clone()` where you store or return something you only borrow.
- `let a = v[i]`, `for a in v` and the `a` in `if o is .Some(a)` **borrow** when the type is not `Copy`. While `a` is still used later, `v` cannot be changed.
- A slice of text or list (`s[1..3]`, `v[1..]`) borrows. Own it with `s[1..3].clone()` for text and `v[1..].to_vec()` for lists.
- Take `[T]` for lists you only read: a `Vec`, an array and a literal all fit. `[T]` has `len`, `[i]`, `to_vec`, `any`, `all`. **`map`, `filter`, `fold`, `sort_by` with closures belong to `Vec`.**

The same rules by example:

<!-- check wrong=1 right=2 code=3 -->
| Not this | Write this | Code |
|---|---|---|
| `fn f(q: u64) -> u64 { q += 1; q }` | `fn f(q: u64) -> u64 { let q = q; q += 1; q }` | `cannot_mutate_immutable_borrow` |
| `fn f(q: str) -> str { q }` | `fn f(q: str) -> str { q.clone() }` | `moved_read_param` |
| `fn f(q: str) -> P { P { x: 0.0, name: q } }` | `fn f(q: str) -> P { P { x: 0.0, name: q.clone() } }` | `moved_read_param` |
| `grow(v)` | `grow(mut v)` | `convention_mismatch` |
| `keep(move s); show(s)` | `keep(s.clone()); show(s)` | `use_after_move` |
| `let q: Vec<P> = []; for a in ps { q.push(a) }` | `let q: Vec<P> = []; for a in ps { q.push(a.clone()) }` | `convention_mismatch` |
| `let q: Vec<str> = []; q.push(s[0..1])` | `let q: Vec<str> = []; q.push(s[0..1].clone())` | `convention_mismatch` |
| `fn f(q: Option<str>) -> str { if q is .Some(a) { a } else { "" } }` | `fn f(q: Option<str>) -> str { if q is .Some(a) { a.clone() } else { "" } }` | `view_escapes` |
| `fn f(q: [str]) -> Vec<P> { let z: Vec<P> = []; for a in q { z.push(P { x: 0.0, name: a }) }; z }` | `fn f(q: [str]) -> Vec<P> { let z: Vec<P> = []; for a in q { z.push(P { x: 0.0, name: a.clone() }) }; z }` | `view_escapes` |
| `let a = names[0]; names.push("z"); show(a)` | `let a = names[0].clone(); names.push("z"); show(a)` | `live_view` |
| `for a in v { v.push(a) }` | `for a in v.clone() { v.push(a) }` | `aliased_loop_source` |
| `let q = names[0]; names[0] = names[1]; names[1] = q` | `names.swap(0, 1)` | `live_view` |

More room, rarely needed in a port:

- `let r = rows[i]` then `r.n = 5` changes a **local copy**, not `rows`. Write `rows[i].n = 5`, or `for r in mut rows { r.n = 5 }`.
- Return a borrowed part as `-> view str` or `-> [T]`; the caller cannot change the source while it uses the result. Fields can hold `view str`.
- `for a in move v` gives owned items. `std.mem.take(mut a)` empties a place and returns the value. `std.mem.replace(mut a, move b)` swaps it.
- Move a field out only from a struct you own. From an element: `.clone()`.

## Structs, enums, matching

```blood
@derive(Copy, Eq, Ord, Hash, Show)
enum Kind { Base, More, Flag(u32) }

enum Expr { Num(f64), Add(Expr, Expr), Name { text: str, line: u64 } }

struct Mod { kind: Kind, value: f64 = 0.0, tag: Option<str> = .None }

fn eval(e: Expr) -> f64 {
    match e {
        .Num(x) => x
        .Add(a, b) => eval(a) + eval(b)
        .Name { text, .. } => text.len().to_f64()
    }
}

test "values" {
    let m = Mod { kind: .Flag(3) }
    let n = Mod { value: 2.0, ..m }
    assert n.kind == .Flag(3) && n.tag is .None
    assert eval(.Add(.Num(1.0), .Name { text: "ab", line: 1 })) == 3.0
    assert "${Kind.More}" == "Kind.More"
    let word = match n.value.to_u64() { 0 => "none", 1 | 2 => "few", q if q < 10 => "some", _ => "many" }
    assert word == "few"
}
```

- `@derive(...)` knows `Copy Eq Ord Hash Show Default`. `.clone()` is built in: **never derive `Clone` or `Debug`.** `==` on your own type needs `Eq`, `<` needs `Ord`, a map key `Eq, Hash`, `"$q"` needs `Show`. `Copy` is refused with a `str` or `Vec` field.
- Variants: `.Name(x)` where the type is known, `Kind.Flag(3)` elsewhere. In patterns the same. Without `Eq`, test with `op is .Add`.
- `match` must cover all cases. Arms end with a newline or a comma. Whole numbers, text, `a | b` and guards (`q if q > 3`) work; ranges and float literals do not. An arm that does nothing is `_ => {}`.
- In the head of `if`, `while`, `for` and `match`, put a struct literal or a closure in parentheses: `if (ps.any { a => a.x > 1.0 }) { }`.

## Control flow

```blood
fn first_big(xs: [f64], limit: f64) -> Option<u64> {
    for i in 0..xs.len() {
        if xs[i] > limit { return .Some(i) }
    }
    .None
}

fn digits(n: u64) -> u64 {
    let n = n
    let count: u64 = 1
    loop {
        n /= 10
        if n == 0 { break count }      // the loop's value
        count += 1
        continue
    }
}

test "loops" {
    assert first_big([1.0, 5.0], 2.0) == .Some(1)
    assert digits(1234) == 4
    let evens = [q * 2 for q in 0..5 if q != 3]
    assert evens.len() == 4
    let pairs: Vec<(str, f64)> = [("a", 1.0), ("b", 2.0)]
    let sum: f64 = 0.0
    for q in pairs { sum += q.1 }
    assert sum == 3.0
}
```

- `if` and `match` are expressions. `for q in a..b`, `a..=b` (empty when `a > b`), `while`, `loop`. No labels: put the inner loop in a function and `return`.
- **`while true { }` does not count as endless:** a function that returns a value from inside needs `loop`.
- Inside `for i in 0..v.len()` you may change `v`; inside `for q in v` you may not. The end of a range is read once.
- `for (a, b) in pairs` and `for (k, v) in m.entries()` work.
- Step or count down with `while`. For `for i in 0..n - 1` make sure `n > 0`, or the subtraction traps.

## Absence and failure

`Option<T>` is a value. A failure is part of the signature: `fails { E }`, after `-> T`. Any struct or enum can be an error; `str` cannot.

```blood
struct BadDigit { at: u64 }
enum Fault { Empty, TooLong { max: u64 } }

fn number(s: str) -> u64 fails { BadDigit, Fault } {
    if s.len() == 0 { fail Fault.Empty }
    let n: u64 = 0
    for i in 0..s.len() {
        let c = s.byte(i)
        if c < '0' || c > '9' { fail BadDigit { at: i } }
        n = n * 10 + (c - '0').to_u64()
    }
    n
}

fn twice(s: str) -> u64 fails { BadDigit, Fault } { number(s)? * 2 }

fn code(s: str) -> u64 {
    try { twice(s)? } catch {
        BadDigit { at } => 1000 + at
        Fault.Empty => 2000
        Fault.TooLong { .. } => 3000
    }
}

fn maybe(s: str) -> Option<u64> { (try number(s)).ok() }

fn first(o: Option<str>) -> Option<u64> {
    let s = o?                          // leaves with .None
    .Some(s.len())
}

fn orelse(s: str) -> u64 {
    let n = number(s) catch { _ => return 7 }
    n + 1
}

test "failures" {
    assert twice("21")? == 42 && code("4x") == 1001 && code("") == 2000
    assert maybe("x") is .None && (number("x") ?? 9) == 9 && orelse("") == 7
    assert first(.Some("abc")) == .Some(3)
    let .Some(q) = maybe("5") else { return }
    assert q == 5
}
```

- `f()?` passes a failure up, and the caller must list it in `fails`. On an `Option` it returns `.None`, so the function must return an `Option`.
- `f() ?? d` gives a default for a failure and for `.None`. `f() catch { .. }` and `try { .. } catch { .. }` handle by type. **For an enum error name the type:** `Fault.Empty`, not `.Empty`. Cover every error or end with `_ => value`. An arm may `return`, `continue` or `break`.
- `v.pop()`, `v.get(i)`, `s.find(t)`, `m.get(k)`, `std.num.parse_f64(s)` **fail**; they do not return an `Option`. As options: `v.try_pop()`, `v.get_cloned(i)`, `m.get_cloned(k)`, `(try s.find(t)).ok()`.
- `Result<T, E>` exists for stored results: `return .Err("text")`, `.Ok(n)`.
- The signature of a function that `blood-anything` calls cannot have `fails`. Return a value for every input.

<!-- check wrong=1 right=2 code=3 -->
| Not this | Write this | Code |
|---|---|---|
| `if v.pop() is .Some(q) { }` | `if v.try_pop() is .Some(q) { }` | `unhandled_failure` |
| `fn f(q: u64) -> u64 { risky(q) }` | `fn f(q: u64) -> u64 fails { Err } { risky(q)? }` | `unhandled_failure` |
| `risky(n) catch { .Empty => 1, .Bad(a) => a }` | `risky(n) catch { Err.Empty => 1, Err.Bad(a) => a }` | `unsupported_pattern` |
| `fn f(q: Option<u64>) -> u64 { q? + 1 }` | `fn f(q: Option<u64>) -> u64 { (q ?? 0) + 1 }` | `type_mismatch` |
| `fn f(q: u64) -> u64 { show("a")? }` | `fn f(q: u64) -> u64 { show("a") }` | `type_mismatch` |
| `fn f(q: str) -> Option<i64> { .Some(std.num.parse_i64(q)?) }` | `fn f(q: str) -> Option<i64> { (try std.num.parse_i64(q)).ok() }` | `unhandled_failure` |

## Text

`str` is UTF-8. Lengths and positions are bytes. Up to 23 bytes need no heap.

```blood
fn shout(s: str) -> str {
    let out = ""
    for c in s.chars() {                       // c is a code point, std.text.Char
        if c == '-' { continue }
        out.push_char(std.text.upper_char(c))
    }
    out
}

test "text" {
    let s = "añ-b"
    assert s.len() == 5 && s.char_count() == 4
    assert s.byte(0) == 'a' && s[3..4] == "-"
    assert shout(s) == "AÑB"
    let out = ""
    for i in 0..3 {
        if i > 0 { out.push(", ") }
        out.push("${i * i}")
    }
    assert out == "0, 1, 4"
    let bytes: [u8] = s                         // the bytes, without a copy
    assert bytes[4] == 'b'
    let price: f64 = 1.5
    assert "$$5 costs ${price * 2.0} {x}" == "$5 costs 3.0 {x}"
}
```

- `"$name"`, `"${expr}"`; `$$` is a dollar; braces alone are text. `r"..."` has no escapes; otherwise `\n \t \" \\ \x41 \u{e9}`. Numbers: `0xff`, `0b101`, `1_000`. No `+` on text: interpolate, or `out.push(text)`.
- `s[i]` does not exist: `s.byte(i)` for a byte, `s[i..j]` for a part. A cut inside a character traps (`utf8_boundary`).
- `"$x"` of a float is the shortest text that reads back, always with `.0` or an exponent: `1.0`, `0.1`, `1e16`, `1e-5`, `NaN`, `inf`. Other formats: [porting.md](porting.md).
- Hot output: `std.bytes.Bytes` or `Vec<u8>` with `push_byte`, `push_str`, then `.to_str() ?? ""`.

## Lists and maps

```blood
struct Hit { name: str, score: f64 }

fn ranking(hits: [Hit]) -> Vec<str> {
    let order = hits.to_vec()
    order.sort_by { a, b => b.score.cmp(a.score).then(a.name.cmp(b.name)) }
    [h.name.clone() for h in order]
}

fn totals(hits: [Hit]) -> Vec<(str, f64)> {
    let m: Map<str, f64> = Map.new()
    for h in hits {
        let old = m.get(h.name) ?? 0.0
        m.insert(h.name.clone(), old + h.score)
    }
    m.entries()                                  // in order of first insertion
}

test "lists" {
    let hits: Vec<Hit> = [Hit { name: "b", score: 1.0 }, Hit { name: "a", score: 1.0 }, Hit { name: "b", score: 3.0 }]
    assert ranking(hits)[0] == "b" && ranking(hits)[1] == "a"
    assert totals(hits)[0].1 == 4.0
    let grid: Vec<Vec<f64>> = Vec.from_fn(3) { i => Vec.filled(4, 0.0) }
    grid[1][2] = 5.0
    assert grid[1][2] + grid[0][0] == 5.0
    let xs: Vec<u64> = [4, 5, 6]
    assert xs.map { a => a + 1 }.fold(0u64) { sum, a => sum + a } == 18
    assert xs.any { a => a == 5 } && (xs.index_of(6) ?? 99) == 2
}
```

- An empty list needs a type: `let q: Vec<u64> = []`. Last item: `v[v.len() - 1]` after a length check.
- `sort`, `sort_by`, `sort_by_key` are stable and change the list in place. Floats: `a.cmp(b)` works, NaN sorts last, `0.0` and `-0.0` count as equal.
- `Map` and `Set` keep insertion order (a key inserted again stays in its place) until a `remove`, which moves the last entry into the gap. Use `shift_remove`, or `std.OrderedMap`, when order matters after removal. There is no sorted map: sort `m.keys()`.
- `for q in m` does not work: `for (k, v) in m.entries()` (copies), or `m.keys_view()[i]` with `m.values_view()[i]`. `m[k]` does not exist.

## Closures and generics

```blood
fn apply(n: u64, f: (u64) -> u64) -> u64 { f(n) }

fn best<T: std.Ord>(xs: [T]) -> u64 {
    let k: u64 = 0
    for i in 1..xs.len() { if xs[i] > xs[k] { k = i } }
    k
}

trait Area { fn area(s: Self) -> f64 }
struct Square { side: f64 }
impl Area for Square { fn area(s: Square) -> f64 { s.side * s.side } }
fn total<T: Area>(xs: [T]) -> f64 {
    let sum: f64 = 0.0
    for q in xs { sum += q.area() }
    sum
}

test "closures" {
    let k: u64 = 3
    assert apply(2) { a => a + k } == 5 && apply(2, { a => a * k }) == 6
    assert best([1.0f64, 4.0, 2.0]) == 1        // a generic gives a literal no type
    assert total([Square { side: 2.0 }]) == 4.0
}
```

- `{ a => .. }`, `{ a, b => .. }`; `|a| ..` also works. A closure can read and change locals around it, and is written directly in the call.
- `let f = { a => a + k }` is refused (`unsupported closure`). Without captures and with a type it works: `let f: fn(u64) -> u64 = { a => a + 1 }`. Prefer a named function.

## Speed and limits

- Release code checks overflow and bounds. `for q in v` avoids bounds checks that `v[i]` keeps. Take `let b: [u8] = s` once instead of many `s.byte(i)`.
- Allocate once: `Vec.with_capacity<f64>(n)`, `q.clear()` in loops, no `.clone()` in hot loops, `v.swap_remove(i)` instead of `v.remove(0)`.
- `@budget(max_steps: 1000000)` above a function stops an endless loop with a trap, `@budget(max_heap_allocs: 0)` proves that nothing allocates. A budget prevents inlining.
- Recursion compiles, but **running out of stack ends the process**, and `gate` refuses a port that calls itself. Use a loop with a `Vec` as the stack.

```blood
fn dot(a: [f64], b: [f64]) -> f64 {
    let n = std.num.min(a.len(), b.len())
    let sum: simd<f64, 4> = std.simd.f64x4.splat(0.0)
    let i: u64 = 0
    while i + 4 <= n {
        sum = sum + std.simd.f64x4.load_slice(a, i) * std.simd.f64x4.load_slice(b, i)
        i += 4
    }
    let rest = sum.reduce_add()
    while i < n {
        rest += a[i] * b[i]
        i += 1
    }
    rest
}

test "dot adds the tail" { assert dot([1.0, 2.0, 3.0, 4.0, 5.0], [1.0, 1.0, 1.0, 1.0, 1.0]) == 15.0 }
```

SIMD adds floats in another order, so it changes the last bits. With `"floats": "exact"` keep the plain loop. The compiler never reorders float operations itself.

## Outside a pure function

A port for `blood-anything` has `caps: []` and needs none of this.

```blood
fn doubled(xs: Vec<u64>) -> Vec<u64> needs { std.tasks.Tasks } { std.tasks.par_map(xs, { q => q * 2 }) }

test "threads" {
    provide { std.tasks.PoolTasks } { assert doubled([1, 2])[1] == 4 }
}

pub fn main() -> u8 needs { std.sys.Stdio } fails { std.sys.IoError } {
    std.sys.Stdio.write_out("hello\n")?
    0
}
```

- Files, clock, network, printing and threads are services: `needs { .. }` on every function on the way, `provide { .. }` in a test, nothing extra in `main`. `package.blood`: `caps: []` forbids them all.
- From C: `@export("name") pub fn ..` and `ffi: Ffi { symbols: ["name"] }` in `package.blood`, then `blood build PKG --emit cdylib --emit-header out.h -o lib.so`. See [embedding.md](embedding.md).

## Commands

| Command | Does |
|---|---|
| `blood new app` | a package that runs |
| `blood check` | types and ownership of everything, about 0.2 s |
| `blood test [-k TEXT] [--show-output] [--release]` | runs tests; exit 2 when there is none |
| `blood run FILE.blood`, `blood run [ENTRY]` | runs `main`; a single file needs no package |
| `blood build ENTRY -o OUT` | an optimized program |
| `blood map --sig 'std.text.*'`, `blood map --sig 'std.*round*'` | **find a function by name**, inside a package, but not in `DIR/port` (`build` then finds a cache there): `blood new /tmp/look && cd /tmp/look` |
| `blood show --docs std.Vec.sort_by` | what one function does |

`blood check` reports the first faults only. Fix them and run it again.
