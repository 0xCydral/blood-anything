# From Go to Blood

Answers: you have this in Go, write that in Blood. Blood 0.0.19. General steps: [porting.md](porting.md).
Names in cells: `x y: f64`, `n k: u64`, `i j: i64`, `w: u32`, `c: u8`, `b: bool`, `s t: str`, `v: Vec<u64>`, `fs: Vec<f64>`, `names: Vec<str>`, `o: Option<u64>`, `m: Map<str, u64>`, `ps: Vec<P>`.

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
| `unicode.IsLetter(r)` | `std.text.is_alphabetic` also accepts some marks and number letters such as `Ⅳ`; the same for ASCII and common letters. Exact: let a Go program print the ranges of `unicode.L` and port them as a `const` table |
| `strings.TrimSpace`, `strings.Fields` | `s.trim()`, `s.split_whitespace()` for ASCII |
| `sort.Slice` | not stable, Blood's sort is; add a tie-breaker |
