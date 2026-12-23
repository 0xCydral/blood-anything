# blood-anything, for coding agents

Write something new in Blood, or port one pure function to it, and check the result. Blood 0.0.19, a young language you have not seen in training:
**it looks like Rust and is not.** Read `docs/llm/blood.md` before writing any `.blood` file. Without this repository, `blood-anything guide PAGE`
prints the same pages: `agents blood porting python javascript lua rust c go errors std output example more embedding windows float_text text_rules original_py`.

| File | Tokens | Open it |
|---|---|---|
| `skills/blood/SKILL.md` | 3.0k | when you write something **new** in Blood, a program or a library: this one page is enough to start |
| `docs/llm/new.md` | 3.0k | next, for a whole program or library: order of work, files, folders, JSON, network, tests in memory |
| `docs/llm/blood.md` | 7.7k | always, first, for a port: the language, right and wrong side by side |
| `docs/llm/porting.md` | 2.9k | always: steps, settings, how languages differ |
| `docs/llm/from-python.md` | 1.7k | your source is Python; else `from-javascript.md` (also TypeScript), `from-lua.md`, `from-rust.md`, `from-c.md`, `from-go.md` |
| `docs/llm/errors.md` | 4.7k | only when the compiler or `diff` complains: search the code |
| `docs/llm/std.md` | 6.1k | when you need a std function: search the name |
| `docs/llm/output.md` | 0.6k | when a program reads the tool's `--json` |
| `docs/llm/example.md` | 1.8k | when you want to see a finished port |
| `docs/llm/more.md` | 0.7k | views, SIMD, threads, files |
| `docs/llm/embedding.md` | 2.4k | when you call a finished port from a program |
| `docs/llm/windows.md` | 0.9k | when you work on Windows or the program runs there |

## Which way

| You want | Read first | Then |
|---|---|---|
| something **new**: a program, or a library for other languages | `skills/blood/SKILL.md`, `docs/llm/new.md` | "Something new" below |
| an **existing** function in Blood, with the same answers | `docs/llm/blood.md`, `docs/llm/porting.md`, `docs/llm/from-LANGUAGE.md` | "A port" below |

## Something new

<!-- OPEN: run with the finished tool. -->
```sh
blood-anything new NAME --kind library '(a: f64) -> f64'   # or --kind program; builds at once
#   write NAME/examples.jsonl, five or more: {"args": [2.0], "ok": 4.0, "why": "worked out by hand: 2 x 2"}
#   write NAME/rules.blood: pub fn rule_NAME(args.., answer) -> bool, true for every input
blood-anything -C NAME lock                                # before the code: at least five examples must fail now
#   write the code and its tests
blood-anything -C NAME build                               # check, test, build
blood-anything -C NAME diff                                # the examples
blood-anything -C NAME fuzz                                # the rules, on fresh inputs
blood-anything -C NAME gate                                # the only command that says PASS. Done means PASS
```

- Never take an expected answer from the program's own output. When the gate shows an input that no example covers, work out its answer by hand.
- A new option in a finished project: add its examples, `lock`, see them fail, then write the code.
- Keep error handling that no example reaches. Test it with a service that fails, or list the line with a reason.

## A port

```sh
export BLOOD=/path/to/blood                       # or `blood` on PATH; also needs clang 16+
cargo build --release                             # makes target/release/blood-anything
blood-anything -C DIR doctor                      # compiler, clang and original found?
blood-anything -C DIR init NAME '(a: f64) -> f64' # only when DIR has no blood-anything.json
blood-anything -C DIR record                      # asks the original; only when there is no recording
#   write DIR/port/src/port.blood and tests in DIR/port/src/port_tests.blood
blood-anything -C DIR build                       # check, test, build; repeat until it passes
blood-anything -C DIR diff                        # against the recording; shows input, your answer, the right answer
blood-anything -C DIR fuzz --count 20000          # against fresh inputs
blood-anything -C DIR gate                        # the only command that says PASS. Done means PASS
```

Lost? `blood-anything -C DIR next` reads the project and names the one next step. Every command also ends with `next:`, and takes `--json`.

## A port in your project

1. **Choose** a pure function that a profiler shows to be hot. If the whole run would get less than 1.3x faster with that function free, stop and say so.
2. **Install:** `git clone https://github.com/0xCydral/blood-anything` or take a local clone, then `cargo install --path . --locked` in it. Without a clone: the install script, see `README.md`, which on Linux also fetches Blood. `blood-anything doctor` then says what is missing and gives the exact command, also for Blood itself with its checksum.
3. **Make a folder** such as `blood/NAME/` in the project: `blood-anything -C blood/NAME init NAME '(..) -> ..'`. Put the original behind the line protocol by importing the project's real function, not a copy.
4. **Port** with the loop above until PASS. Commit everything in the folder but `.work/` and `.blood/`.
5. **Embed** as in `docs/llm/embedding.md`: load once, read the trap flag after every call, keep the original as the fallback behind a setting.

- **Project on Linux:** everything runs there. The library is `blood/NAME/.work/libbridge.so`.
- **Project on Windows:** a native compiler, linked once, or building on Linux and checking on the PC: `docs/llm/windows.md`. The library is `.work\bridge.dll`.

## Ten rules that prevent most errors

1. `let q: u64 = 5`: every number needs a type from somewhere; `1.0` is a float, `1` is not. No `let mut`, `let` can change.
2. Convert by method: `n.to_f64()`, `w.to_u64()`. No `as`, no mixing. Indexes and lengths are `u64`.
3. Integers trap on overflow and below zero, in release too: `saturating_sub`, `wrapping_mul`, or a wider type.
4. No `&`, no imports, no `impl Type`, no `iter()`, no macros. Paths use dots: `std.text.join`, `Op.Add`.
5. `.Some(x)`, `.None`, `if o is .Some(q) { }`, `o ?? 0`. Never bare `Some`, `if let`, `unwrap`.
6. Take a list as `[T]`, return it as `Vec<T>`, also where the project's signature says `-> [T]`. Parameters are borrowed: `.clone()` text, lists and structs that you return, push or store. `f(mut a)` to change `a`.
7. `v.pop()`, `m.get(k)`, `s.find(t)`, `parse_f64(s)` fail rather than return an option: `m.get(k) ?? 0.0`, `v.try_pop()`.
8. Text: `"$a ${n + 1}"` and `out.push(..)`, no `+`. `s.byte(i)`, `s[a..b]`. Lengths are bytes.
9. Keep the order of float operations. Look up rounding, `max`, `%` and float-to-text on the page of your source language.
10. A test must not have the name of a function. Never edit the original, the recording or `port/package.blood`.

Add ties, limits, empty lists and every branch to `inputs.jsonl` before `record`: random inputs miss them.

Tested on fresh agents, for ports and for new programs: `docs/llm/evaluation.md` has the results and what stays hard.

## Working on this repository

`python3 scripts/docs.py check` compiles every example in these pages. After editing a page run `python3 scripts/docs.py make`.
`cargo test`, and `blood-anything selftest` with a compiler. The selftest uses up to 1 GB in the temporary folder and removes it, also what a cancelled run left. Set `TEMP` (`TMPDIR` on Linux) to use another disk.
