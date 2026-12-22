# blood-anything

Move one slow, pure function to [Blood](https://github.com/anomalyco/blood) and prove that it still gives the same answers. You keep
the original; the tool records its answers, builds the port with the real compiler and compares the two on recorded and fresh inputs.

**For people:** Blood is early pre-alpha, and this tool works with Blood 0.0.19 only. MIT licensed. The rest is written for coding agents.

## Paste this into your coding agent

```text
Port the function FUNCTION in FILE to Blood with blood-anything, and prove it answers like the original.
Get https://github.com/0xCydral/blood-anything (or use the clone at PATH), run `cargo install --path .` in it, and read its
AGENTS.md, docs/llm/blood.md and docs/llm/porting.md completely before you write any code: Blood is newer than your training and is not Rust.
Work in blood/FUNCTION/ of my project. Do not change the original or its recorded answers to make a check pass.
You are done when `blood-anything -C blood/FUNCTION gate` says PASS. Then show me the report, including what it lists as not tested.
```

## For agents

Replace FUNCTION, FILE and, if you already have a copy, PATH. Start at [AGENTS.md](AGENTS.md). All pages in one file: [llms-full.txt](llms-full.txt). From the installed tool: `blood-anything guide`.
To install the skill, copy `skills/blood-port/` to your skills folder; it needs only the installed tool.

## Example

`examples/isqrt` replaces a Python function. On Linux, with `blood` on `PATH` (or `BLOOD` set) and Clang 16 or newer:

```text
$ blood-anything -C examples/isqrt record
recorded 212 different inputs, each asked twice; the original refused 0

$ blood-anything -C examples/isqrt gate
pass     recording  212 inputs, unchanged, and the original still gives the same answers; it refused 0
pass     literals   1 recorded answers are written in the port (4294967295); 3 are tolerated
pass     sources    3 files, no way out of the port
pass     build      blood check, blood test and blood build all succeeded (blood 0.0.19 (...))
pass     recorded   212 of 212 inputs give the same answer
pass     held-out   5000 of 5000 inputs give the same answer, none of them recorded, seed ...
pass     speed      needs 1.30x, got 22.47x in at least 3 of 4 rounds (median 24.86x, 18.52x to 36.17x, 11 rounds)
      original 1672.6 ns per case, by its own clock
      port     70.2 ns per case, 212 cases per call, packing and unpacking in Rust included
      port     107.8 ns per case, 1 case per call
      a call that carries nothing: 22.6 ns
pass     unchanged  the port, the original and the recording did not change during the run
...
PASS
```

The full output is in `docs/linux-proof.txt`, `docs/linux-probe.txt` and `docs/windows.txt`.

## Your own function

1. `blood-anything -C myport init area '(w: f64, h: f64) -> f64'` writes `blood-anything.json` and `port/`.
2. Point `"original"` at your program. It reads one JSON object per line and answers with one per line:

   | It gets | It answers |
   |---|---|
   | `{"args":[2.0,3.5]}` | `{"ok":7.0}`, or `{"err":"why"}` for an input it refuses |
   | `{"bench":[[2.0,3.5],[1.0,1.0]],"reps":100}` | `{"ns":48211}`, its own time for all cases, 100 times |

   NaN and the infinities travel as `"NaN"`, `"Infinity"` and `"-Infinity"`. A missing optional value is `null`.
   Requests are plain ASCII; answers must be UTF-8.
3. `record`, write the port in `port/src/port.blood` and at least one test beside it, then `build`, `diff`, `fuzz`, `bench` and `gate`.

**Types:** `u8` to `u64`, `i8` to `i64`, `f32`, `f64`, `bool`, `str`, lists `[T]`, optional `T?`, and records named in
`"records"`. `examples/all_types` uses all kinds.

**Settings** in `blood-anything.json`:

| Setting | Meaning | Default |
|---|---|---|
| `domain` | limits on the inputs: `min`, `max`, `max_len`, `finite`, by argument or `argument.field` | none |
| `floats` | `"exact"` (same bits) or `{"relative": 1e-12}` | exact |
| `cases`, `seed` | inputs to record. Your own go in `inputs.jsonl`, one list of arguments per line | 300, 1 |
| `held_out` | fresh inputs in `gate` | 2000 |
| `min_speedup`, `batch` | speed needed, and cases per call | 1.3, 256 |
| `max_refused` | recorded inputs the original may refuse; they are not compared | 0 |

## Windows

Blood 0.0.19 has no Windows release, but it can write Windows code from Linux:

```text
linux$    blood-anything -C examples/isqrt build --windows bundle
windows>  blood-anything -C examples\isqrt gate --bundle bundle
```

The PC needs the Visual Studio 2022 C++ Build Tools and a Windows SDK. It needs neither Blood nor LLVM. The bundle must
match the port, the project file and its own hashes. That `blood check` and `blood test` passed on the other machine is
the bundle's word, and the report says so.

## Calling a port from your program

The generated library has one function. `.work/bridge.h` declares it after a build:

```c
uint64_t ba_call(uint64_t count, const uint8_t *input, size_t input_len, uint8_t *out, size_t out_len);
int32_t  blood_cdylib_last_trap(void);
```

- **Read the trap flag after every call, on the same thread.** After an overflow or a bad index the call returns 0, which
  looks like an answer. Only the flag tells them apart.
- **On Windows, never unload the DLL.** Once a live thread has used Blood's heap, unloading ends the process (0xC0000005).
- **Running out of stack ends the process** on both systems, and an endless loop never returns. Neither sets a flag.
- **A trap loses the heap memory that call owned.** After a trap, stop using the port.

## What a PASS does not prove

- That the port is equal for every input. It is testing, not a proof. Each report lists what it did not test.
- That there is no cheat of a kind `selftest` does not plant. It checks 16, for example a copied answer table, an edited
  recording and a crash on one rare value.
- That a rare value is found when it is not written in the source. Literals in the code are always tried; others only by chance.
- That your whole program gets faster. The time is for the function, called from Rust.
- Anything about the original's own time: it is measured by the original's clock and only checked against the wall clock.

On Linux x86-64 the port runs with files, network and starting programs blocked by the kernel. On Windows it does not.

## Credit

The method follows [rust-anything](https://github.com/erkamyaman/rust-anything) and
[rattle-anything](https://github.com/fatihuzuntas/rattle-anything), both MIT. No code was copied from them. MIT licensed.

Not related to [agnogad/blood-anything](https://github.com/agnogad/blood-anything), an earlier demo of the same idea with a
simulated build, or to the npm and crates.io packages of that name. This project is not affiliated with the makers of Blood.
