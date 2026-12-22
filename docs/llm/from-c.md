# From C to Blood

Answers: you have this in C, write that in Blood. Blood 0.0.19. General steps: [porting.md](porting.md).
Names in cells: `x y: f64`, `n k: u64`, `i j: i64`, `w: u32`, `c: u8`, `b: bool`, `s t: str`, `v: Vec<u64>`, `fs: Vec<f64>`, `names: Vec<str>`, `o: Option<u64>`, `m: Map<str, u64>`, `ps: Vec<P>`.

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
