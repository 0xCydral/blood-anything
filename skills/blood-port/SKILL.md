---
name: blood-port
description: Port one pure function from Python, JavaScript, TypeScript, Lua, Rust, C or Go to the Blood language and prove with blood-anything that it answers like the original. Use when a task mentions `blood-anything`, or asks to port, replace or speed up an existing function with Blood. For anything new in Blood use the skill `blood`.
---

# Port a function to Blood

Blood is newer than your training. Do not write it from habit: it looks like Rust and is not.

The tool carries its own documentation. Check it is there: `blood-anything guide`. Missing? The install script is at https://github.com/0xCydral/blood-anything#install; from a clone, `cargo install --path . --locked`. Building a port also needs the Blood 0.0.19 compiler (`$BLOOD` or `blood` on PATH) and clang 16+, on Linux x86-64; `blood-anything doctor` says what is missing.

1. Read `blood-anything guide agents`, `guide blood`, `guide porting` and the page of the source language (`guide python`, `javascript`, `lua`, `rust`, `c` or `go`), whole. About 15,000 tokens; they save far more. Search the other pages only when needed.
2. New port: `blood-anything -C DIR init NAME '(a: f64, xs: [u64]) -> f64'`, then put the original behind the line protocol (`guide original_py` prints a complete example). Existing port: read `DIR/blood-anything.json`, the original, and a few lines of `DIR/cases.jsonl`.
3. Put ties, limits, empty inputs and one input per branch in `DIR/inputs.jsonl`, then `blood-anything -C DIR record`.
4. Write `DIR/port/src/port.blood` and a test in `DIR/port/src/port_tests.blood`.
5. Repeat `build`, `diff`, `fuzz --count 20000`. For a compiler code or a trap: `blood-anything guide errors | grep CODE`. For a function: `blood-anything guide std | grep NAME`.
6. Stop only at `gate` with PASS. Report the verdict, the speed, what the report lists as not tested, and mistakes of the original that you kept.

Never edit the original's behaviour, `cases.jsonl`, `recording.json` or `port/package.blood` to get a PASS. To call the port from a program: `blood-anything guide embedding`.
