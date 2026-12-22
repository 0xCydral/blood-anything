# From Rust to Blood

Answers: you have this in Rust, write that in Blood. Blood 0.0.19. General steps: [porting.md](porting.md).
Names in cells: `x y: f64`, `n k: u64`, `i j: i64`, `w: u32`, `c: u8`, `b: bool`, `s t: str`, `v: Vec<u64>`, `fs: Vec<f64>`, `names: Vec<str>`, `o: Option<u64>`, `m: Map<str, u64>`, `ps: Vec<P>`.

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
