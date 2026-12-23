# Porting a function to Blood

Answers: how to move one function from another language to Blood so that `gate` says PASS. Blood 0.0.19.

**Then open the page of your source language, only that one:** [Python](from-python.md), [JavaScript and TypeScript](from-javascript.md), [Lua](from-lua.md), [Rust](from-rust.md), [C](from-c.md), [Go](from-go.md). A full port from start to PASS: [example.md](example.md).

## Steps

1. **Choose one pure function:** its answer depends only on its arguments. No files, clock, random numbers, network or global state. If it has some, pass them in as arguments or leave that part outside.
2. `blood-anything -C DIR init NAME '(a: u64, xs: [f64]) -> f64'`. Types: `u8`..`u64`, `i8`..`i64`, `f32`, `f64`, `bool`, `str`, `[T]`, `T?`, and records in `"records"`.
3. Put the original behind the line protocol (below) and name its command and files in `blood-anything.json`.
4. Set `"domain"`: the inputs the real program can send, not smaller. Without limits the tool also tries NaN, infinities, the largest integers, empty lists, `\u0000`, emoji.
5. **Write `inputs.jsonl`:** one list of arguments per line, for every branch, every exit and every rounding tie. Random inputs seldom hit a magic word, an exact limit or a rounding tie of your number of decimals.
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
| `cases` 300, `held_out` 2000 | recorded inputs, and fresh inputs in `gate`; fewer than 2000 are refused |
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

`JSON.stringify(-0)` is `0`. If the answer can be `-0`, write the text `-0.0` into the line yourself, or let the port return `x + 0.0`, which turns `-0.0` into `0.0`. JavaScript numbers lose digits of `u64` and `i64` above 2^53: use `f64` or 32-bit types in the signature.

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

## Text and number helpers

**Text beyond ASCII:** copy `recipes/text_rules.blood` (`blood-anything guide text_rules`). It has `py_strip(s)`, `js_trim(s)`, `js_length(s)` and `js_cmp(a, b)`, the order that `<` and `sort()` use in JavaScript. `s.trim()` only removes space, tab, form feed and line ends. Python's `<`, Go's and Rust's agree with Blood's.

**Regular expressions** do not exist in std: write a loop over `s.byte(i)`.

**Floats as text:** copy `recipes/float_text.blood` into `port/src/` (`blood-anything guide float_text` prints it). It has `py_repr(x)`, `js_string(x)`, `c_g(x, 14)` for `%.14g`, `go_g(x)`, `rust_display(x)`. For a fixed number of decimals: `std.text.fmt_f64_fixed_ties_even(x, 2)` is Python, C, Lua, Rust and Go; `std.text.fmt_f64_fixed(x, 2)` rounds ties away as `toFixed` does. Both clamp at 18 decimals, write `NaN`, `inf` and `-inf`, and keep the sign of a negative zero: `-0.00`.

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
