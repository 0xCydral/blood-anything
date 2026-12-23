---
name: blood
description: Write, build, test and debug programs and libraries in the Blood language. Use when a task mentions Blood, `.blood` files, `package.blood` or `blood check/test/build/run`, says "write it in Blood", or needs a language for a fast pure core that another program calls. To replace an existing function and prove that it answers the same, use the skill `blood-port`.
---

# Write Blood

Blood 0.0.19 is an early pre-alpha, newer than your training. **It looks like Rust and is not.** Copy the forms below, and look up the rest.

## Compiler

`blood --version` must say 0.0.19. If `blood` is not on PATH, try `$BLOOD`. Nothing there?

```sh
# Linux x86-64 with AVX2; also needs clang 16 or newer
curl -fsSLO https://github.com/anomalyco/blood/releases/download/v0.0.19/blood-0.0.19-linux-x86_64.tar.gz
echo '1ed9c1a22f26a5de04901a0cd2ac4e5dc86fc74dc1151231d30cc01f88a1b9c8  blood-0.0.19-linux-x86_64.tar.gz' | sha256sum -c - &&
  mkdir -p ~/blood-0.0.19 && tar xzf blood-0.0.19-linux-x86_64.tar.gz -C ~/blood-0.0.19 && export PATH=~/blood-0.0.19:$PATH
```

Windows has no release. Look for `%LOCALAPPDATA%\Programs\Blood\bin\blood.exe` and run it by that path. Not there: [how to build it once](https://github.com/0xCydral/blood-anything/blob/main/docs/llm/windows.md).

`check`, `show` and `map` need no Clang; `test`, `run` and `build` do. Not on PATH? Look in `C:\Program Files\LLVM\bin` and `C:\LLVM*\bin`, and set `BLOOD_CC` to its `clang.exe`. Don't search the whole disk: ask, or start with `blood test --engine vm`, which needs none.

## Work like this

```sh
blood new app && cd app          # app/main.blood with a main and a test; a library: blood new app --lib
blood check                      # types and ownership. After every function you write, not at the end
blood test                       # -k TEXT picks tests, --show-output shows dbg(x)
blood run -- ARG                 # or without a package: blood run FILE.blood -- ARG
blood build app.main -o app.out  # NAMESPACE.FUNCTION; release build
```

1. Write one function and its `test`, then `blood check`. One syntax error hides all other faults, so run it again after each fix.
2. **Never guess a library function.** Inside a package: `blood map --sig 'std.*trim*'` finds it by name, `blood show --docs std.Vec.sort_by` explains it. For files and printing show the service: `blood show --docs std.sys.Stdio`. `blood guide std` is an overview, `blood guide list` names more topics.
3. Message not clear? Search its code, such as `view_escapes`, in the page `errors` (last section): each has a wrong and a right line.

## A program

```blood
namespace count

fn filled(text: str) -> u64 {
    let n: u64 = 0
    for line in text.lines() { if line.trim().len() > 0 { n += 1 } }
    n
}

pub fn main() -> u8 needs { std.sys.Env, std.sys.Fs, std.sys.Stdio } {   // arguments, files, printing
    let args = std.os.args()                      // without the program's own name
    if args.len() != 1 {
        std.sys.Stdio.eprintln("usage: count FILE")
        return 2
    }
    try {
        let n = filled(std.sys.Fs.read_text(args[0])?)
        std.sys.Stdio.write_out("$n\n")?
        0
    } catch {
        std.sys.IoError { path, .. } => { std.sys.Stdio.eprintln("cannot read or write: $path"); 1 }
        std.Malformed { .. } => { std.sys.Stdio.eprintln("not UTF-8 text"); 1 }
    }
}

test "empty lines do not count" { assert filled("a\n\n b \n") == 2 && filled("") == 0 }
```

`package.blood` names the start: `entry: "count.main"`. Keep the work in functions without `needs`, like `filled`: easy to test. A helper that reads files says `needs { std.sys.Fs } fails { std.sys.IoError }`.

## Have it checked

With the tool [blood-anything](https://github.com/0xCydral/blood-anything) new code gets a judge. It fits one function that only calculates, or a program with arguments, standard input, output and files:

```sh
blood-anything new NAME --kind library '(xs: [f64]) -> f64'    # or --kind program
blood-anything -C NAME next                                     # names the one next step, until gate says PASS
```

The order is examples and rules by hand, `lock`, the code, `gate`. The page `new` has the files and what each refusal asks for. Without the tool: write the examples as tests before the code.

## The language in one example

```blood
@derive(Copy, Eq, Show)
enum Kind { Cash, Card(u32) }
struct Sale { name: str, price: f64, kind: Kind = .Cash }
struct BadPrice { at: u64 }

fn Sale.with_tax(s: Sale) -> f64 { s.price * 1.19 }          // a method: sale.with_tax()

fn prices(line: str) -> Vec<f64> fails { BadPrice } {
    let out: Vec<f64> = []
    for part in line.split(",") {
        out.push(std.num.parse_f64(part.trim()) catch { _ => fail BadPrice { at: out.len() } })
    }
    out
}

fn totals(sales: [Sale]) -> Vec<(str, f64)> {                 // read a list as [T], return Vec<T>
    let m: Map<str, f64> = Map.new()
    for s in sales { m.insert(s.name.clone(), (m.get(s.name) ?? 0.0) + s.price) }
    let rows = m.entries()
    rows.sort_by { a, b => b.1.cmp(a.1).then(a.0.cmp(b.0)) }
    rows
}

test "sales" {
    let sales = [Sale { name: "tea", price: 2.0 }, Sale { name: "ink", price: 5.0, kind: .Card(7) }]
    assert totals(sales)[0].0 == "ink" && prices("1, 2.5")?[1] == 2.5
    assert (try prices("1,x")).is_err()
    let text = match sales[1].kind { .Cash => "cash", .Card(n) if n > 5 => "card $n", _ => "card" }
    assert text == "card 7"
}
```

## What goes wrong most

Here `n: u64`, `w: u32`, `o: Option<u64>`, `v: Vec<u64>`, `names: Vec<str>`, and `grow` changes its list.

<!-- check wrong=1 right=2 code=3 -->
| Not this | Write this | Message |
|---|---|---|
| `let q = 5; q == 5` | `let q: u64 = 5; q == 5` | `untyped_literal` |
| `n as f64 * 2` | `n.to_f64() * 2.0` | `syntax_error` |
| `n + w` | `n + w.to_u64()` | `type_mismatch` |
| `if let Some(q) = o { }` | `if o is .Some(q) { show("$q") }` | `syntax_error` |
| `let q = v.pop()` | `let q = v.try_pop()`, `let q = v.pop() ?? 0` | `unhandled_failure` |
| `fn f(q: str) -> str { q }` | `fn f(q: str) -> str { q.clone() }` | `moved_read_param` |
| `let q: Vec<str> = []; q.push(names[0])` | `let q: Vec<str> = []; q.push(names[0].clone())` | `convention_mismatch` |
| `grow(v)` | `grow(mut v)` | `convention_mismatch` |
| `fn f(q: [u64]) -> [u64] { [a + 1 for a in q] }` | `fn f(q: [u64]) -> Vec<u64> { [a + 1 for a in q] }` | `type_mismatch` |
| `fn f() -> u64 { std.sys.Clock.now() }` | `fn f() -> u64 needs { std.sys.Clock } { std.sys.Clock.now() }` | `service_wiring` |

Numbers: `u8 u16 u32 u64 i8 i16 i32 i64 f32 f64`, nothing wider. Lengths and indexes are `u64`. In text: `"$a ${s.price * 2.0}"`, and `$$` for a dollar. `let` can always change. There are no imports, `let mut`, `as`, `&`, macros, `+` on text, `impl Type`, `self`, `unwrap`, iterators (`iter`, `zip`, `sum`), range patterns, loop labels, `const` inside a function or `/* */`. Full paths instead: `std.text.join`. A test must not have the name of a function.

## A library for other languages

Change `package.blood` to this: no rights, and the exported names.

```text
Package { name: "stats", caps: [], ffi: Ffi { symbols: ["stats_*"] } }
```

```blood
namespace stats

/// Writes the mean to `out[0]` and returns 1. Returns 0 when there is no answer.
@export("stats_mean")
pub fn mean(xs: [f64], mut out: [f64]) -> u32 {
    if xs.len() == 0 { return 0 }
    let sum: f64 = 0.0
    for x in xs { sum += x }
    out[0] = sum / xs.len().to_f64()
    1
}
```

`blood build stats --emit cdylib --emit-header stats.h -o libstats.so` (Windows: `stats.dll`). A list arrives in C as pointer and length, and cannot be returned: fill a `mut out: [T]`, and return the length needed when it is too short. An export has no `fails`, keeps nothing from one call to the next, and cannot be called by other Blood functions, only by tests.

```python
import ctypes
lib = ctypes.CDLL("./libstats.so")                    # load once; on Windows unloading ends the process
lib.stats_mean.argtypes = [ctypes.c_void_p, ctypes.c_size_t] * 2
lib.stats_mean.restype = ctypes.c_uint32              # the C types are in stats.h

def mean(xs):
    a, out = (ctypes.c_double * len(xs))(*xs), (ctypes.c_double * 1)()
    ok = lib.stats_mean(a, len(xs), out, 1)
    if lib.blood_cdylib_last_trap():                  # after every call, on the same thread
        raise RuntimeError("stats_mean trapped")
    return out[0] if ok else None
```

Node and browsers: `blood build stats --target wasm32-unknown-unknown --emit cdylib -o stats.wasm`. It needs LLVM 19 or newer, and `wasm-ld` on PATH or named by `BLOOD_WASM_LD`. A trap throws there. The page `embedding` has the caller.

## Dangers

- **A trap in a library returns 0 and looks like an answer.** Only `blood_cdylib_last_trap()` tells, and the next good call clears it. So let 0 mean "no answer", as above. A program ends with exit code 101.
- **Integers trap on overflow, below zero and on division by zero, a list on a bad index, in release builds too.** `a.checked_add(b)?` fails with `std.Overflow`, `a.saturating_sub(b)`, `a.wrapping_mul(b)`, or compare first.
- **Missing data must not become 0.** Write `?? 0` only where 0 is the true answer. Otherwise return an `Option`, `fails { E }`, or a status.
- **Running out of stack ends the whole process**, and an endless loop never returns. Use loops with an end, and a `Vec` as the stack.

## More

Pages: `https://raw.githubusercontent.com/0xCydral/blood-anything/main/docs/llm/NAME.md`, or `blood-anything guide NAME` where that tool is installed.

- `new`: a whole program, step by step: files, folders, JSON, network, threads, and tests without disk or screen.
- `blood`: the whole language, wrong beside right. Read it before you write more than about 100 lines.
- `errors`: every compiler code and trap, with its fix. Search it.
- `std`: signatures of pure std functions. Search it.
- `embedding`: calling Blood from C, Rust, Python and Node, structs, threads, Windows.
- `more`: views, SIMD, threads.

All in one file: https://raw.githubusercontent.com/0xCydral/blood-anything/main/llms-full.txt. The repository: https://github.com/0xCydral/blood-anything.
