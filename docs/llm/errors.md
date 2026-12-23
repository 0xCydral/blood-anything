# Compiler answers and traps

Answers: what a Blood message means and what to change. Blood 0.0.19. Each `Wrong` cell was compiled and gave that code; each fix compiles.

A message looks like `[check] rejected type_mismatch: expected `u64`, found `u32` (port.f) at port/src/port.blood:6:9`. Find the code
below. `hint:` lines are usually right. Programs can read these tables: first cell the code, last cell the fix.
Names in cells: `x y: f64`, `n k: u64`, `i j: i64`, `w: u32`, `s t: str`, `v: Vec<u64>`, `names: Vec<str>`, `o: Option<u64>`, `ps: Vec<P>`.

## Refused by the compiler

<!-- check code=1 wrong=3 right=4 -->
| Code | Means | Wrong | Fix |
|---|---|---|---|
| `aliased_call_arguments` | One argument is lent as `mut` and used again in the same call | `both(mut v, v)` | Copy the second one first: `let q = v.clone(); both(mut v, q)` |
| `aliased_loop_source` | The loop body changes the list it walks | `for q in v { v.push(q) }` | Walk by index: `for q in 0..v.len() { v.push(v[q]) }`, or walk a `v.clone()` |
| `argument_arity_mismatch` | Too many or too few arguments | `show(s, t)` | Match the signature: `show(s)` |
| `cannot_mutate_immutable_borrow` | A parameter without `mut` is written to | `fn f(q: u64) -> u64 { q += 1; q }` | Copy it first: `fn f(q: u64) -> u64 { let q = q; q += 1; q }`, or declare it `mut` to change the caller's value |
| `convention_mismatch` | The function changes or keeps the argument, and the call only lends it | `let q: Vec<str> = []; q.push(names[0])` | Give a copy where it is kept: `let q: Vec<str> = []; q.push(names[0].clone())`; write `mut` where it is changed: `grow(mut v)` |
| `derive_attr` | This trait cannot be derived | `@derive(Clone) struct Q { a: u64 }` | Remove it, every type has clone already: `struct Q { a: u64 }` |
| `dot_call` | The type has no such method, or the variable has no known type | `n.min(k)` | Look in std.md; many are plain functions: `std.num.min(n, k)`. For an empty list give the type: `let q: Vec<u64> = []; q.push(n)` |
| `duplicate_definition` | Two items share a name; a test counts, so it must not be named like a function | `test "show" { assert true }` | Rename one: `test "show counts" { assert true }` |
| `extra_struct_field` | The struct has no such field | `P { x: 1.0, z: 2.0 }` | Remove it: `P { x: 1.0 }` |
| `infinite_loop_without_type` | A loop without `break` or `return` | `loop { n += 1 }` | Give it an exit: `loop { n += 1; if n > 9 { break } }` |
| `invalid_copy` | A type with text or lists cannot be `Copy` | `@derive(Copy) struct Q { a: str }` | Drop it and clone where needed: `struct Q { a: str }` |
| `invalid_index_type` | Indexes are unsigned | `v[j]` | Convert: `v[j.to_u64()]` |
| `invalid_operator` | The type has no such operator | `s + t` | For text `"$s$t"` or `s.push(t)`; bits of a number are flipped with `~w` |
| `literal_out_of_range` | The number does not fit the type | `let q: u64 = -1` | Use a wider or signed type: `let q: i64 = -1` |
| `live_view` | Something still in use borrows from what you change | `let q = names[0]; names.push("z"); show(q)` | Copy the borrowed part: `let q = names[0].clone(); names.push("z"); show(q)` |
| `loop_arity_mismatch` | `continue(..)` must pass every loop value | `loop (a: u64 = 0, z: u64 = 0) { if a > 3 { break }; continue(a + 1) }` | Pass all: `loop (a: u64 = 0, z: u64 = 0) { if a > 3 { break }; continue(a + 1, z) }` |
| `loop_fallthrough` | A path through a `loop` with state ends in neither `continue(..)` nor `break` | `loop (a: u64 = 0) { if a > 3 { break }; a += 1 }` | End it: `loop (a: u64 = 0) { if a > 3 { break }; continue(a + 1) }` |
| `missing_struct_field` | A field without a default is missing | `P { n: 1 }` | Write it: `P { x: 0.0, n: 1 }` |
| `move_from_index` | A list element cannot be moved out | `keep(move names[0])` | Copy it: `keep(names[0].clone())` |
| `moved_read_param` | A borrowed parameter is returned or stored | `fn f(q: str) -> str { q }` | Return a copy: `fn f(q: str) -> str { q.clone() }`, or take it over: `fn f(move q: str) -> str { q }` |
| `non_exhaustive_match` | A case is missing in `match` or `catch` | `match op { .Add => 1u64 }` | Add the case or a default: `match op { .Add => 1u64, _ => 0 }` |
| `not_built_yet` | A form that this version cannot compile, often a character above ASCII in single quotes | `let q: u32 = 'é'` | Use the number: `let q: u32 = 233` |
| `old_syntax` | A form that was removed | `let mut q: u64 = 0` | Every `let` can change: `let q: u64 = 0` |
| `region_escape_return` | A slice from an arena leaves its block | `fn f() -> [f64] { provide { std.mem.Arena } { std.slice.new(3, 0.0) } }` | Use a list: `fn f() -> Vec<f64> { Vec.filled(3, 0.0) }` |
| `service_wiring` | The code uses files, clock, printing or threads | `fn f() -> u64 { std.sys.Clock.now() }` | A port has no services: pass the value in, as in `fn f(now: u64) -> u64 { now }`. To print while testing: `dbg(n)` |
| `syntax_error` | The text cannot be read | `n as f64` | Read the message, it names the form to write; see the next table |
| `trait_impl` | The type lacks a trait: `==` needs Eq, `<` needs Ord, a map key Eq and Hash, text in quotes Show; also `for` over a map | `P { x: 1.0 } == P { x: 2.0 }` | Derive it: `@derive(Eq) struct Q { a: u64 }`. Over a map: `for (a, z) in m.entries() { show(a) }` |
| `type_mismatch` | Two types meet that differ | `n + w` | Convert one side: `n + w.to_u64()`; see the table below |
| `unbound_name` | The name does not exist, needs its full path, or is `priv` in another file | `let q: Option<u64> = Some(n)` | Check the spelling, and write `pub` on a function that another file calls. Variants take a dot: `let q: Option<u64> = .Some(n)`. Std needs its path: `std.text.join(names, ",")` |
| `unhandled_failure` | The call can fail, and nothing handles it | `let q = v.pop()` | Default: `let q = v.pop() ?? 0`. As an option: `let q = v.try_pop()`. Pass on: `fn f(q: u64) -> u64 fails { Err } { risky(q)? }` |
| `unknown_field` | No field of that name | `ps[0].z` | The message lists the fields: `ps[0].x` |
| `unsupported_pattern` | This pattern is not allowed here, for example a float, or an error variant without its type | `risky(n) catch { .Empty => 1, _ => 0 }` | Name the error type: `risky(n) catch { Err.Empty => 1, _ => 0 }`. For floats use `if` |
| `untyped_literal` | A number or list with nothing to take its type from | `let q = 5; q == 5` | Write the type: `let q: u64 = 5; q == 5` or `5u64` |
| `use_after_move` | The value was given away before | `keep(move s); show(s)` | Give a copy: `keep(s.clone()); show(s)` |
| `view_escapes` | A borrowed part is returned, or kept longer than its source. **The line to change is the one marked `borrowed here`**, often a loop variable stored in a struct or list without `.clone()`; the first line is only where it leaves | `fn f(q: [str]) -> str { q[0] }` | Return a copy: `fn f(q: [str]) -> str { q[0].clone() }` |
| `view_escapes` | The same, when a list of views is made from a **part** of a text (`s[1..]`) and kept | `fn f(q: str) -> u64 { let z = std.text.lines_views(q[1..]); z.len() }` | Copy the part first, or hand it to a function of its own: `fn f(q: str) -> u64 { let part = q[1..].clone(); let z = std.text.lines_views(part); z.len() }` |

Some messages have no code:

<!-- check message=1 wrong=2 right=3 -->
| Message | Wrong | Fix |
|---|---|---|
| `unsupported closure` | `let q = { (a: u64) -> u64 => a + n }` | Write the closure in the call, `v.map { a => a + n }`, or make it a function |
| `BorrowedWrite` | `let q: Vec<(str, u64)> = [("a", 1)]; for a in q { dbg(a.0) }` | `dbg` and other calls that keep the value need a copy: `let q: Vec<(str, u64)> = [("a", 1)]; for a in q { dbg(a.0.clone()) }` |
| `unsupported construct: index_nominal` | `s[0]` | A byte is `s.byte(0)`, a part is `s[0..1]` |

**`[lower] rejected emit: I/O errno 2` on Windows**, while `check` passes: a file path became longer than 260 characters. The compiler adds
about 190 characters below the package folder. Move the project to a shorter folder, or use a `blood.exe` linked with `scripts/blood.manifest`,
as `scripts/windows-compiler.ps1` does; Windows must also have `LongPathsEnabled` set to 1.

## `syntax_error`, by message

<!-- check message=1 wrong=2 right=3 -->
| Message contains | Wrong | Fix |
|---|---|---|
| `no `as` cast` | `n as f64` | `n.to_f64()` |
| `Blood has no `&`` | `show(&s)` | `show(s)` |
| `a path uses dots` | `Op::Add` | `Op.Add` |
| `Blood has no macros` | `println!("a")` | `dbg("a")` in a test |
| `no range patterns` | `match n { 0..=9 => 1u64, _ => 2 }` | `match n { a if a <= 9 => 1u64, _ => 2 }` |
| `trailing brace closure` | `if v.any { a => a > 1 } { }` | `if (v.any { a => a > 1 }) { }` |
| `expected a newline or ';'` | `let q: u64 = 5 q += 1` | one statement per line; a struct literal in an `if` head needs parentheses |
| `expected a newline or ';'` | `match try risky(n) { .Ok(a) => a, .Err(_) => 0 }` | parentheses around `try` in a head: `match (try risky(n)) { .Ok(a) => a, .Err(_) => 0 }` |
| `expected comma, newline or }` | `match n { 1 => { 2u64 } _ => 3 }` | a comma or a new line after each arm |
| `not a name here` | `trait Q { fn f(self) -> f64 }` | `trait Q { fn f(a: Self) -> f64 }` |
| ``impl` is only for traits` | `impl P { fn f(q: P) -> f64 { q.x } }` | `fn P.f(q: P) -> f64 { q.x }` |
| `expected `=`, found` | `let q: u64; q = 1` | `let q: u64 = 0; q = 1`, or `let q: u64 = if b { 1 } else { 2 }` |
| `compound assignment to a computed place` | `m.values_view_mut()[0] += 1` | `m.insert(s.clone(), (m.get(s) ?? 0) + 1)` |
| `a string takes double quotes` | `let q = 'abc'` | `let q = "abc"`; loop labels do not exist either |
| `expected braced item body` | `fn f(q: u64) fails { Err } -> u64 { q }` | `fn f(q: u64) -> u64 fails { Err } { q }` |
| `is a keyword` | `let region: u64 = 1` | another name; `region`, `recur` are taken |
| `unsupported word in this position` | `fn f() -> u64 { fn g() -> u64 { 1 }; g() }` | move the inner function out |

## `type_mismatch`, by situation

<!-- check wrong=2 code=4 right=3 -->
| Situation | Wrong | Right | |
|---|---|---|---|
| whole number in float arithmetic | `x * 2 + 1` | `x * 2.0 + 1.0` | `type_mismatch` |
| expected `()`, found a value: an `if` without `else` | `fn f(q: u64) -> u64 { if q > 1 { 5 }; 6 }` | `fn f(q: u64) -> u64 { if q > 1 { return 5 }; 6 }` | `type_mismatch` |
| expected `()`: the last call of a function returns something | `fn f(mut q: Vec<u64>) { q.try_pop() }` | `fn f(mut q: Vec<u64>) { let _ = q.try_pop() }` | `type_mismatch` |
| expected a value, found `()`: `while true` | `fn f(q: u64) -> u64 { while true { if q > 0 { return 1 } } }` | `fn f(q: u64) -> u64 { loop { q > 0; return 1 } }` | `type_mismatch` |
| expected a value, found `()`: a path without a value | `fn f(q: u64) -> u64 { if q > 0 { return 1 } }` | `fn f(q: u64) -> u64 { if q > 0 { return 1 }; 0 }` | `type_mismatch` |
| `?` on a call that cannot fail | `fn f(q: str) -> u64 { show(q)? }` | `fn f(q: str) -> u64 { show(q) }` | `type_mismatch` |
| `?` on an option in a function without one | `fn f(q: Option<u64>) -> u64 { q? }` | `fn f(q: Option<u64>) -> u64 { q ?? 0 }` | `type_mismatch` |
| expected `Vec<T>`, found `[T]`: a new list returned as a slice | `fn f(q: [u64]) -> [u64] { [a + 1 for a in q] }` | `fn f(q: [u64]) -> Vec<u64> { [a + 1 for a in q] }` | `type_mismatch` |
| expected `str`, found `view str`: `.clone()` of a view is a view | `let q = std.text.lines_views(s); let z: str = q[0].clone()` | `let q = std.text.lines_views(s); let z: str = q[0].to_owned()` | `type_mismatch` |
| branches differ | `if b { 1.0 } else { 0u64 }` | `if b { 1.0f64 } else { 0.0 }` | `type_mismatch` |
| cannot prove the refined type | `t.push_char('x')` ; `let q: u32 = 65; t.push_char(q)` | `t.push_scalar(65)`, `t.push_char(std.text.Char('x'))` | `type_mismatch` |

## Traps while running

Inside the library a trap makes the call return 0 and sets a flag; `diff` shows it as `trap: CODE ... at FILE:LINE`.

<!-- check code=1 wrong=3 right=4 -->
| Code | Means | Wrong | Fix |
|---|---|---|---|
| `integer_overflow` | A result does not fit, or an unsigned one went below 0 | `k - n` | Compare first, `if k > n { k - n } else { 0 }`, use `k.saturating_sub(n)`, `n.wrapping_mul(k)`, or a wider type |
| `bounds_check` | An index or range outside the list | `v[n]` | Check the length, or `v.get(n) ?? 0`; for ranges `v[0..std.num.min(n, v.len())]` |
| `division_by_zero` | `/` or `%` by 0 on integers | `n / (k - 2)` | Test the divisor: `if k > 2 { n / (k - 2) } else { 0 }` |
| `shift_out_of_bounds` | Shift by the width or more | `w << 32` | Test the count: `if w < 32 { w << w } else { 0 }` |
| `utf8_boundary` | A cut inside a character | `show("é"[0..1])` | Cut where a character starts: `show(s[0..s.floor_char_boundary(1)])`, or work on bytes |
| `requires_violation` | A std function got a value it forbids, for example a byte above 127 for text | `t.push_byte(c + 100)` | Read `blood show --docs`; for any character `t.push_scalar(233)` |
| `step_budget_exceeded` | More steps than `@budget(max_steps: ..)` above the function allows | `limited(99)` | Look for a loop that does not end; then raise the limit |
| `assert failed` | An `assert` was false; both sides are printed | `assert n == k` | Compare with what the original answers |

No trap, the process ends: stack overflow by deep recursion. No end at all: an endless loop.

## Answers from `blood-anything`

| It says | Do |
|---|---|
| `the port has no current build` | `build` |
| `port/.blood/... is not text` | a cache from `blood map` or `blood show` run inside `port/`: delete `port/.blood` |
| `the port does not build` | the lines above it; or a failing test |
| `port/package.blood differs from the one init writes` | restore it: `name "port"`, `src "src"`, `caps []` |
| `contains ...` under `sources` | the port may not use services, C or raw memory |
| `recorded answers are written in the port` | compute the value |
| exit code 2, 3 | wrong usage or project file; no compiler |
