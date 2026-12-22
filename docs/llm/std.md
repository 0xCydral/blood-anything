# The standard library a port needs

Answers: which std function exists, and its exact signature. Blood 0.0.19. Made by `scripts/std_page.py` from the compiler's own list.

- `f(s: str)` in `std.text` is called `s.f()`; the same for `Vec`, `Map`, numbers. Std names need the full path, except `Vec Map Set Option Result Box Ordering`.
- `mut v` as the first parameter: `v.f(..)` changes `v`. `fails { NotFound }`: write `?` or `?? default`. A parameter without `mut` or `move` only reads.
- `|T| -> U` is a closure: `v.map { a => a + 1 }`. `[T: std.Eq]` means the item type must derive it.
- **Not listed? Search by name:** `blood map --sig 'std.*round*'`, then `blood show --docs std.f64.round`. Needs a package folder. **Not `DIR/port`**, where it leaves a cache that `build` refuses: `blood new /tmp/look && cd /tmp/look`, and run it there.

## Whole numbers (`std.u64`, the same in every integer type)

- Most exist in `u8 u16 u32 i8 i16 i32 i64` too. `n.checked_add(k) ?? 0`. `std.u64.MAX`, `std.i64.MIN`. No `pow`, `abs_diff`, `is_multiple_of`.
- `to_*` never fails: it cuts bits between integers, and clamps from floats.

```text
std.u64.checked_add(a: u64, b: u64) -> u64 fails { Overflow }
std.u64.checked_sub(a: u64, b: u64) -> u64 fails { Overflow }
std.u64.checked_mul(a: u64, b: u64) -> u64 fails { Overflow }
std.u64.checked_div(a: u64, b: u64) -> u64 fails { std.DivByZero }
std.u64.checked_rem(a: u64, b: u64) -> u64 fails { std.DivByZero }
std.u64.saturating_add(lhs: u64, rhs: u64) -> u64
std.u64.saturating_sub(lhs: u64, rhs: u64) -> u64
std.u64.saturating_mul(lhs: u64, rhs: u64) -> u64
std.u64.wrapping_add(lhs: u64, rhs: u64) -> u64
std.u64.wrapping_sub(lhs: u64, rhs: u64) -> u64
std.u64.wrapping_mul(lhs: u64, rhs: u64) -> u64
std.u64.rotate_left(x: u64, n: u64) -> u64
std.u64.rotate_right(x: u64, n: u64) -> u64
std.u64.leading_zeros(x: u64) -> u64
std.u64.trailing_zeros(x: u64) -> u64
std.u64.popcount(x: u64) -> u64
std.u64.swap_bytes(x: u64) -> u64
std.u64.mul_hi(lhs: u64, rhs: u64) -> u64
std.u64.isqrt(n: u64) -> u64
std.u64.to_f64(x: u64) -> f64
std.u64.to_i64(x: u64) -> i64
std.u64.to_u32(x: u64) -> u32
std.u64.to_u8(x: u64) -> u8
std.i64.abs(x: i64) -> i64
std.i64.unsigned_abs(x: i64) -> u64
std.i64.div_floor(a: i64, b: i64) -> i64
std.i64.rem_floor(a: i64, b: i64) -> i64
std.i64.to_u64(x: i64) -> u64
std.i64.to_i32(x: i64) -> i32
std.num.min<T: std.Ord>(move a: T, move b: T) -> T
std.num.max<T: std.Ord>(move a: T, move b: T) -> T
std.num.clamp<T: std.Ord>(move x: T, move lo: T, move hi: T) -> T
```

## Floats (`std.f64`, also `std.f32`)

- Constants: `std.f64.NAN INFINITY NEG_INFINITY MAX MIN EPSILON PI E TAU`.
- `min`/`max` ignore a NaN; `minimum`/`maximum` return it and order `-0.0` below `0.0`. `round`: ties away from zero.

```text
std.f64.abs(x: f64) -> f64
std.f64.floor(x: f64) -> f64
std.f64.ceil(x: f64) -> f64
std.f64.trunc(x: f64) -> f64
std.f64.round(x: f64) -> f64
std.f64.round_ties_even(x: f64) -> f64
std.f64.fract(x: f64) -> f64
std.f64.sqrt(x: f64) -> f64
std.f64.cbrt(x: f64) -> f64
std.f64.pow(x: f64, y: f64) -> f64
std.f64.exp(x: f64) -> f64
std.f64.exp2(x: f64) -> f64
std.f64.expm1(x: f64) -> f64
std.f64.ln(x: f64) -> f64
std.f64.log2(x: f64) -> f64
std.f64.log10(x: f64) -> f64
std.f64.log1p(x: f64) -> f64
std.f64.sin(x: f64) -> f64
std.f64.cos(x: f64) -> f64
std.f64.tan(x: f64) -> f64
std.f64.asin(x: f64) -> f64
std.f64.acos(x: f64) -> f64
std.f64.atan(x: f64) -> f64
std.f64.atan2(y: f64, x: f64) -> f64
std.f64.sinh(x: f64) -> f64
std.f64.cosh(x: f64) -> f64
std.f64.tanh(x: f64) -> f64
std.f64.hypot(x: f64, y: f64) -> f64
std.f64.min(a: f64, b: f64) -> f64
std.f64.max(a: f64, b: f64) -> f64
std.f64.minimum(a: f64, b: f64) -> f64
std.f64.maximum(a: f64, b: f64) -> f64
std.f64.clamp(x: f64, lo: f64, hi: f64) -> f64   traps unless lo <= hi
std.f64.copysign(x: f64, y: f64) -> f64
std.f64.signum(x: f64) -> f64
std.f64.rem_euclid(x: f64, rhs: f64) -> f64
std.f64.fma(a: f64, b: f64, c: f64) -> f64
std.f64.is_nan(x: f64) -> bool
std.f64.is_finite(x: f64) -> bool
std.f64.is_infinite(x: f64) -> bool
std.f64.to_bits(x: f64) -> u64
std.f64.from_bits(x: u64) -> f64
std.f64.to_f32(x: f64) -> f32
std.f64.to_i64(x: f64) -> i64
std.f64.to_u64(x: f64) -> u64
std.f64.to_i32(x: f64) -> i32
std.f64.to_u32(x: f64) -> u32
```

## Text to number

- No spaces, no `_`. `+5`, `.5`, `5.`, `1e5`, `nan`, `inf`, `infinity` in any case are read; `1e999` is `inf`.

```text
std.num.parse_f64(s: str) -> f64 fails { Malformed }
std.num.parse_i64(s: str) -> i64 fails { Malformed, Overflow }
std.num.parse_u64(s: str) -> u64 fails { Malformed, Overflow }
std.num.parse_i32(s: str) -> i32 fails { Malformed, Overflow }
std.num.parse_u32(s: str) -> u32 fails { Malformed, Overflow }
std.num.parse_u64_radix(s: str, radix: u8) -> u64 fails { Malformed, Overflow }   traps unless radix >= 2 && radix <= 36
```

## Number to text

- `"$x"` is the shortest text that reads back. `decimals` above 18 becomes 18. Float text of other languages: `recipes/float_text.blood`.

```text
std.text.show<T: std.Show>(x: T) -> str
std.text.fmt_f64_fixed(x: f64, decimals: u64) -> str
std.text.fmt_f64_fixed_ties_even(x: f64, decimals: u64) -> str
std.text.fmt_f64_sci(x: f64, decimals: u64) -> str
std.text.fmt_hex_u64(x: u64, width: u64) -> str
std.text.fmt_hex_u64_upper(x: u64, width: u64) -> str
std.text.push_u64(mut s: str, x: u64)
std.text.push_i64(mut s: str, x: i64)
std.text.push_u64_pad_start(mut s: str, x: u64, width: u64, fill: std.text.Char)
std.text.push_f64_shortest(mut s: str, x: f64)
std.text.push_f64_shortest_compact(mut s: str, x: f64)
```

## Text

- Call them as methods: `s.trim()`. A function that `fails { NotFound }`: `s.find(t) ?? s.len()`. `s[a..b]` is a part, `s.byte(i)` a byte.
- `trim`, `split_whitespace` know only ASCII spaces. `upper`, `lower` map one letter to one letter. Comparing (`<`, `cmp`) goes by bytes.
- On a part of a local, copy first: `s[a..b].clone().replace("x", "")`. Otherwise the result counts as borrowed (`view_escapes`).

```text
std.text.len(s: str) -> u64
std.text.is_empty(s: str) -> bool
std.text.byte(s: str, i: u64) -> u8
std.text.char_count(s: str) -> u64
std.text.chars(s: view str) -> std.text.Chars
std.text.char_indices(s: view str) -> std.text.CharIndices
std.text.starts_with(s: str, prefix: str) -> bool
std.text.ends_with(s: str, suffix: str) -> bool
std.text.contains(s: str, needle: str) -> bool
std.text.count(s: str, needle: str) -> u64
std.text.find(s: str, needle: str) -> u64 fails { NotFound }
std.text.find_from(s: str, needle: str, from: u64) -> u64 fails { NotFound }
std.text.rfind(s: str, needle: str) -> u64 fails { NotFound }
std.text.strip_prefix(s: str, prefix: str) -> str fails { NotFound }
std.text.strip_suffix(s: str, suffix: str) -> str fails { NotFound }
std.text.trim(s: str) -> str
std.text.trim_start(s: str) -> str
std.text.trim_end(s: str) -> str
std.text.split(s: str, sep: str) -> Vec<str>
std.text.splitn(s: str, sep: str, n: u64) -> Vec<str>
std.text.split_once(s: str, sep: str) -> std.text.Pair fails { NotFound }
std.text.rsplit_once(s: str, sep: str) -> std.text.Pair fails { NotFound }
std.text.split_whitespace(s: str) -> Vec<str>
std.text.lines(s: str) -> Vec<str>
std.text.join(parts: Vec<str>, sep: str) -> str
std.text.replace(s: str, from: str, to: str) -> str
std.text.repeat(s: str, n: u64) -> str
std.text.upper(s: str) -> str
std.text.lower(s: str) -> str
std.text.ascii_upper_str(s: str) -> str
std.text.ascii_lower_str(s: str) -> str
std.text.eq_ignore_ascii_case(a: str, b: str) -> bool
std.text.cmp(a: str, b: str) -> Ordering
std.text.push(mut s: str, x: str)
std.text.push_byte(mut s: str, b: u8)   traps unless b < 128
std.text.push_char(mut s: str, c: std.text.Char)
std.text.push_scalar(mut s: str, c: u32)
std.text.push_pad_start(mut s: str, x: str, width: u64, fill: std.text.Char)
std.text.push_pad_end(mut s: str, x: str, width: u64, fill: std.text.Char)
std.text.clear(mut s: str)
std.text.with_capacity(cap: u64) -> str
std.text.is_char_boundary(s: str, at: u64) -> bool
std.text.floor_char_boundary(s: str, at: u64) -> u64
std.text.get_view(s: str, from: u64, to: u64) -> Option<view str>
std.text.from_scalar(c: u32) -> str
std.text.from_utf8_lossy(bytes: [u8]) -> str
std.text.from_utf8_slice(bytes: [u8]) -> str fails { Malformed }
```

## One character

- `c` from `s.chars()` is a `std.text.Char`; `let q: u32 = c` gives the number. From a number: `std.text.Char(q)` traps when invalid, `s.push_scalar(q)` does not need it.

```text
std.text.is_ascii_digit(b: u8) -> bool
std.text.is_ascii_alpha(b: u8) -> bool
std.text.is_ascii_alnum(b: u8) -> bool
std.text.is_ascii_space(b: u8) -> bool
std.text.is_ascii_upper(b: u8) -> bool
std.text.is_ascii_lower(b: u8) -> bool
std.text.ascii_lower(b: u8) -> u8
std.text.ascii_upper(b: u8) -> u8
std.text.is_alphabetic(c: std.text.Char) -> bool
std.text.is_alphanumeric(c: std.text.Char) -> bool
std.text.is_whitespace(c: std.text.Char) -> bool
std.text.lower_char(c: std.text.Char) -> std.text.Char
std.text.upper_char(c: std.text.Char) -> std.text.Char
```

## Lists (`Vec<T>`)

- `[]`, `[1, 2]`, `[f(a) for a in v if a > 1]`. `v[i]`, `v[a..b]` trap outside the list. `==` compares item by item.
- `sort`, `sort_by`, `sort_by_key` are stable. Closures: `v.sort_by { a, b => b.x.cmp(a.x).then(a.name.cmp(b.name)) }`.

```text
std.Vec.new<T>() -> Vec<T>
std.Vec.with_capacity<T>(cap: u64) -> Vec<T>
std.Vec.filled<T>(n: u64, move x: T) -> Vec<T>
std.Vec.from_fn<T>(n: u64, f: |u64| -> T fails E) -> Vec<T> fails E
std.Vec.len<T>(v: Vec<T>) -> u64
std.Vec.is_empty<T>(v: Vec<T>) -> bool
std.Vec.push<T>(mut v: Vec<T>, move x: T)
std.Vec.pop<T>(mut v: Vec<T>) -> T fails { NotFound }
std.Vec.try_pop<T>(mut v: Vec<T>) -> Option<T>
std.Vec.insert<T>(mut v: Vec<T>, i: u64, move x: T) fails { NotFound }
std.Vec.remove<T>(mut v: Vec<T>, i: u64) -> T fails { NotFound }
std.Vec.try_remove<T>(mut v: Vec<T>, i: u64) -> Option<T>
std.Vec.swap_remove<T>(mut v: Vec<T>, i: u64) -> T fails { NotFound }
std.Vec.swap<T>(mut v: Vec<T>, i: u64, j: u64)
std.Vec.clear<T>(mut v: Vec<T>)
std.Vec.truncate<T>(mut v: Vec<T>, len: u64)
std.Vec.append_move<T>(mut v: Vec<T>, move more: Vec<T>)
std.Vec.append_copy<T: std.Copy>(mut v: Vec<T>, more: Vec<T>)
std.Vec.append_cloned<T: std.Clone>(mut v: Vec<T>, more: Vec<T>)
std.Vec.get<T: std.Clone>(v: Vec<T>, i: u64) -> T fails { NotFound }
std.Vec.get_cloned<T: std.Clone>(v: Vec<T>, i: u64) -> Option<T>
std.Vec.get_view<T>(v: Vec<T>, i: u64) -> Option<view T>
std.Vec.contains<T: std.Eq>(v: Vec<T>, x: T) -> bool
std.Vec.index_of<T: std.Eq>(v: Vec<T>, x: T) -> u64 fails { NotFound }
std.Vec.find<T: std.Clone>(v: Vec<T>, pred: |T| -> bool) -> Option<T>
std.Vec.find_index<T>(v: Vec<T>, pred: (T) -> bool) -> Option<u64>
std.Vec.binary_search<T: std.Ord>(v: Vec<T>, x: T) -> u64 fails { NotFound }
std.Vec.any<T>(v: Vec<T>, pred: |T| -> bool) -> bool
std.Vec.all<T>(v: Vec<T>, pred: |T| -> bool) -> bool
std.Vec.count<T>(v: Vec<T>, pred: |T| -> bool) -> u64
std.Vec.map<T, U>(v: Vec<T>, f: |T| -> U) -> Vec<U>
std.Vec.filter<T: std.Clone>(v: Vec<T>, keep: (T) -> bool) -> Vec<T>
std.Vec.fold<T, U>(v: Vec<T>, move init: U, f: |U, T| -> U) -> U
std.Vec.for_each<T>(v: Vec<T>, f: (T) -> ())
std.Vec.retain<T>(mut v: Vec<T>, keep: |T| -> bool fails E) fails E
std.Vec.dedup<T: std.Eq>(mut v: Vec<T>)
std.Vec.reverse<T>(mut v: Vec<T>)
std.Vec.sort<T: std.Ord>(mut v: Vec<T>)
std.Vec.sort_unstable<T: std.Ord>(mut v: Vec<T>)
std.Vec.sort_by<T>(mut v: Vec<T>, cmp: |T, T| -> Ordering fails E) fails E
std.Vec.sort_by_key<T, K: std.Ord>(mut v: Vec<T>, key: |T| -> K fails E) fails E
std.Vec.slice<T: std.Clone>(v: Vec<T>, from: u64, to: u64) -> Vec<T>
std.Vec.view_of<T>(v: Vec<T>) -> [T]
std.Vec.reserve<T>(mut v: Vec<T>, spare: u64)
```

## Slices (`[T]`)

- What a list parameter is. For `map`, `filter`, `fold`, `contains`: `xs.to_vec()` first, or a loop.

```text
std.slice.len<T>(xs: [T]) -> u64
std.slice.is_empty<T>(xs: [T]) -> bool
std.slice.to_vec<T: std.Clone>(xs: [T]) -> Vec<T>
std.slice.any<T>(s: [T], pred: |T| -> bool) -> bool
std.slice.all<T>(s: [T], pred: |T| -> bool) -> bool
std.slice.find_index<T>(s: [T], pred: |T| -> bool) -> Option<u64>
std.slice.partition_point<T>(xs: [T], pred: |T| -> bool fails E) -> u64 fails E
std.slice.binary_search_by<T>(xs: [T], cmp: |T| -> Ordering fails E) -> u64 fails { NotFound, E }
std.slice.swap<T>(mut xs: [T], i: u64, j: u64)
std.slice.sort<T: std.Ord>(mut xs: [T])
std.slice.sort_by<T>(mut xs: [T], cmp: |T, T| -> Ordering fails E) fails E
std.slice.fill<T: std.Clone>(mut xs: [T], x: T)
std.slice.copy_from<T: std.Copy>(mut dst: [T], src: [T]) -> u64
std.slice.eq<T: std.Eq>(a: [T], b: [T]) -> bool
std.slice.cmp<T: std.Ord>(a: [T], b: [T]) -> Ordering
```

## Maps

- `let m: Map<str, f64> = Map.new()`. Add up: `m.insert(k.clone(), (m.get(k) ?? 0.0) + x)`. Walk: `for (k, v) in m.entries()`.
- Order is that of first insertion. `remove` moves the last entry into the gap, `shift_remove` keeps the order.

```text
std.Map.new<K, V>() -> Map<K, V>
std.Map.with_capacity<K, V>(n: u64) -> Map<K, V>
std.Map.insert<K: std.Eq + std.Hash, V>(mut m: Map<K, V>, move k: K, move v: V)
std.Map.get<K: std.Eq + std.Hash, V: std.Clone>(m: Map<K, V>, k: K) -> V fails { NotFound }
std.Map.get_cloned<K: std.Eq + std.Hash, V: std.Clone>(m: Map<K, V>, k: K) -> Option<V>
std.Map.get_view<K: std.Eq + std.Hash, V>(m: Map<K, V>, k: K) -> Option<view V>
std.Map.contains<K: std.Eq + std.Hash, V>(m: Map<K, V>, k: K) -> bool
std.Map.remove<K: std.Eq + std.Hash, V>(mut m: Map<K, V>, k: K) -> Option<V>
std.Map.shift_remove<K: std.Eq + std.Hash, V>(mut m: Map<K, V>, k: K) -> Option<V>
std.Map.len<K, V>(m: Map<K, V>) -> u64
std.Map.is_empty<K, V>(m: Map<K, V>) -> bool
std.Map.clear<K, V>(mut m: Map<K, V>)
std.Map.keys<K: std.Clone, V>(m: Map<K, V>) -> Vec<K>
std.Map.values<K, V: std.Clone>(m: Map<K, V>) -> Vec<V>
std.Map.entries<K: std.Clone, V: std.Clone>(m: Map<K, V>) -> Vec<(K, V)>
std.Map.keys_view<K, V>(m: Map<K, V>) -> [K]
std.Map.values_view<K, V>(m: Map<K, V>) -> [V]
std.Map.for_each<K, V>(m: Map<K, V>, f: |K, V| -> () fails E) fails E
std.Map.modify<K: std.Eq + std.Hash, V>( mut m: Map<K, V>, k: K, f: |mut V| -> () fails E, ) -> bool fails E
std.Map.ensure<K: std.Eq + std.Hash, V>(mut m: Map<K, V>, move k: K, move init: V) -> u64
std.Map.push_entry<K: std.Eq + std.Hash, T>(mut m: Map<K, Vec<T>>, move k: K, move item: T)
std.Set.new<T>() -> Set<T>
std.Set.insert<T: std.Eq + std.Hash>(mut s: Set<T>, move x: T) -> bool
std.Set.contains<T: std.Eq + std.Hash>(s: Set<T>, x: T) -> bool
std.Set.remove<T: std.Eq + std.Hash>(mut s: Set<T>, x: T) -> bool
std.Set.shift_remove<T: std.Eq + std.Hash>(mut s: Set<T>, x: T) -> bool
std.Set.len<T>(s: Set<T>) -> u64
std.Set.items<T: std.Clone>(s: Set<T>) -> Vec<T>
std.Set.items_view<T>(s: Set<T>) -> [T]
```

## Options, results, order

- `o ?? d`, `o is .Some(q)`, `let .Some(q) = o else { return }`, `(try f()).ok()`. `a.cmp(b)` gives `.Less`, `.Equal` or `.Greater`.

```text
std.Option.is_some<T>(o: Option<T>) -> bool
std.Option.is_none<T>(o: Option<T>) -> bool
std.Option.unwrap_or<T>(move o: Option<T>, move fallback: T) -> T
std.Option.map<T, U>(move o: Option<T>, f: |move T| -> U fails E) -> Option<U> fails E
std.Option.and_then<T, U>(move o: Option<T>, f: |move T| -> Option<U> fails E) -> Option<U> fails E
std.Option.filter<T>(move o: Option<T>, keep: |T| -> bool fails E) -> Option<T> fails E
std.Option.ok_or<T, X>(move o: Option<T>, move error: X) -> Result<T, X>
std.Option.take<T: std.Storable>(mut o: Option<T>) -> Option<T>
std.Result.is_ok<T, E>(r: Result<T, E>) -> bool
std.Result.is_err<T, X>(r: Result<T, X>) -> bool
std.Result.ok<T, E>(move r: Result<T, E>) -> Option<T>
std.Result.err<T, X>(move r: Result<T, X>) -> Option<X>
std.Result.unwrap_or<T, X>(move r: Result<T, X>, move fallback: T) -> T
std.Result.map<T, X, U>(move r: Result<T, X>, f: |move T| -> U fails E) -> Result<U, X> fails E
Ordering.reverse(o: Ordering) -> Ordering
Ordering.then(o: Ordering, other: Ordering) -> Ordering
std.mem.take<T: std.Default + std.Storable>(mut place: T) -> T
std.mem.replace<T: std.Storable>(mut place: T, move value: T) -> T
std.mem.swap<T: std.Storable>(mut a: T, mut b: T)
```

## Bytes

- `let b: [u8] = s` views the bytes of a text. Build with `Vec<u8>`: `out.push(c)`, then `out.into_str() ?? ""`.

```text
std.Vec.push_str(mut v: Vec<u8>, s: str)
std.Vec.push_bytes(mut v: Vec<u8>, bytes: [u8])
std.Vec.into_str(move v: Vec<u8>) -> str fails { Malformed }
std.Vec.to_str(v: Vec<u8>) -> str fails { Malformed }
std.text.from_hex(s: str) -> Vec<u8> fails { Malformed }
std.text.to_hex(bs: Vec<u8>) -> str
```

## SIMD

- Lanes: `f64x4 f32x8 u8x32 u64x4 i32x8` and others. `+ - *` work on `simd<f64, 4>`.

```text
std.simd.f64x4.splat(x: f64) -> simd<f64, 4>
std.simd.f64x4.load_slice(xs: [f64], at: u64) -> simd<f64, 4>
std.simd.f64x4.store_slice(v: simd<f64, 4>, mut dst: [f64], at: u64)
```


