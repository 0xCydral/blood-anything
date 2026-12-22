# The standard library a port needs

Answers: which std function exists, and its exact signature. Blood 0.0.19. Made by `scripts/std_page.py` from the compiler's own list.

- Under `std.text:` the line `trim(s: str) -> str` is `std.text.trim(s)`, or as a method `s.trim()`; the same for `Vec`, `Map`, numbers. Std names need the full path, except `Vec Map Set Option Result Box Ordering`.
- `mut v` as the first parameter: `v.f(..)` changes `v`. `fails { NotFound }`: write `?` or `?? default`. A parameter without `mut` or `move` only reads.
- `|T| -> U` is a closure: `v.map { a => a + 1 }`. `[T: std.Eq]` means the item type must derive it.
- **Not listed? Search by name:** `blood map --sig 'std.*round*'`, then `blood show --docs std.f64.round`. Needs a package folder. **Not `DIR/port`**, where it leaves a cache that `build` refuses: `blood new /tmp/look && cd /tmp/look`, and run it there.

## Whole numbers (`std.u64`, the same in every integer type)

- Most exist in `u8 u16 u32 i8 i16 i32 i64` too. `n.checked_add(k) ?? 0`. `std.u64.MAX`, `std.i64.MIN`. No `pow`, `abs_diff`, `is_multiple_of`.
- `to_*` never fails: it cuts bits between integers, and clamps from floats.

```text
std.u64:
  checked_add(a: u64, b: u64) -> u64 fails { Overflow }
  checked_sub(a: u64, b: u64) -> u64 fails { Overflow }
  checked_mul(a: u64, b: u64) -> u64 fails { Overflow }
  checked_div(a: u64, b: u64) -> u64 fails { std.DivByZero }
  checked_rem(a: u64, b: u64) -> u64 fails { std.DivByZero }
  saturating_add(lhs: u64, rhs: u64) -> u64
  saturating_sub(lhs: u64, rhs: u64) -> u64
  saturating_mul(lhs: u64, rhs: u64) -> u64
  wrapping_add(lhs: u64, rhs: u64) -> u64
  wrapping_sub(lhs: u64, rhs: u64) -> u64
  wrapping_mul(lhs: u64, rhs: u64) -> u64
  rotate_left(x: u64, n: u64) -> u64
  rotate_right(x: u64, n: u64) -> u64
  leading_zeros(x: u64) -> u64
  trailing_zeros(x: u64) -> u64
  popcount(x: u64) -> u64
  swap_bytes(x: u64) -> u64
  mul_hi(lhs: u64, rhs: u64) -> u64
  isqrt(n: u64) -> u64
  to_f64(x: u64) -> f64
  to_i64(x: u64) -> i64
  to_u32(x: u64) -> u32
  to_u8(x: u64) -> u8
std.i64:
  abs(x: i64) -> i64
  unsigned_abs(x: i64) -> u64
  div_floor(a: i64, b: i64) -> i64
  rem_floor(a: i64, b: i64) -> i64
  to_u64(x: i64) -> u64
  to_i32(x: i64) -> i32
std.num:
  min<T: std.Ord>(move a: T, move b: T) -> T
  max<T: std.Ord>(move a: T, move b: T) -> T
  clamp<T: std.Ord>(move x: T, move lo: T, move hi: T) -> T
```

## Floats (`std.f64`, also `std.f32`)

- Constants: `std.f64.NAN INFINITY NEG_INFINITY MAX MIN EPSILON PI E TAU`.
- `min`/`max` ignore a NaN; `minimum`/`maximum` return it and order `-0.0` below `0.0`. `round`: ties away from zero.

```text
std.f64:
  abs(x: f64) -> f64
  floor(x: f64) -> f64
  ceil(x: f64) -> f64
  trunc(x: f64) -> f64
  round(x: f64) -> f64
  round_ties_even(x: f64) -> f64
  fract(x: f64) -> f64
  sqrt(x: f64) -> f64
  cbrt(x: f64) -> f64
  pow(x: f64, y: f64) -> f64
  exp(x: f64) -> f64
  exp2(x: f64) -> f64
  expm1(x: f64) -> f64
  ln(x: f64) -> f64
  log2(x: f64) -> f64
  log10(x: f64) -> f64
  log1p(x: f64) -> f64
  sin(x: f64) -> f64
  cos(x: f64) -> f64
  tan(x: f64) -> f64
  asin(x: f64) -> f64
  acos(x: f64) -> f64
  atan(x: f64) -> f64
  atan2(y: f64, x: f64) -> f64
  sinh(x: f64) -> f64
  cosh(x: f64) -> f64
  tanh(x: f64) -> f64
  hypot(x: f64, y: f64) -> f64
  min(a: f64, b: f64) -> f64
  max(a: f64, b: f64) -> f64
  minimum(a: f64, b: f64) -> f64
  maximum(a: f64, b: f64) -> f64
  clamp(x: f64, lo: f64, hi: f64) -> f64   traps unless lo <= hi
  copysign(x: f64, y: f64) -> f64
  signum(x: f64) -> f64
  rem_euclid(x: f64, rhs: f64) -> f64
  fma(a: f64, b: f64, c: f64) -> f64
  is_nan(x: f64) -> bool
  is_finite(x: f64) -> bool
  is_infinite(x: f64) -> bool
  to_bits(x: f64) -> u64
  from_bits(x: u64) -> f64
  to_f32(x: f64) -> f32
  to_i64(x: f64) -> i64
  to_u64(x: f64) -> u64
  to_i32(x: f64) -> i32
  to_u32(x: f64) -> u32
```

## Text to number

- No spaces, no `_`. `+5`, `.5`, `5.`, `1e5`, `nan`, `inf`, `infinity` in any case are read; `1e999` is `inf`.

```text
std.num:
  parse_f64(s: str) -> f64 fails { Malformed }
  parse_i64(s: str) -> i64 fails { Malformed, Overflow }
  parse_u64(s: str) -> u64 fails { Malformed, Overflow }
  parse_i32(s: str) -> i32 fails { Malformed, Overflow }
  parse_u32(s: str) -> u32 fails { Malformed, Overflow }
  parse_u64_radix(s: str, radix: u8) -> u64 fails { Malformed, Overflow }   traps unless radix >= 2 && radix <= 36
```

## Number to text

- `"$x"` is the shortest text that reads back. `decimals` above 18 becomes 18. Float text of other languages: `recipes/float_text.blood`.

```text
std.text:
  show<T: std.Show>(x: T) -> str
  fmt_f64_fixed(x: f64, decimals: u64) -> str
  fmt_f64_fixed_ties_even(x: f64, decimals: u64) -> str
  fmt_f64_sci(x: f64, decimals: u64) -> str
  fmt_hex_u64(x: u64, width: u64) -> str
  fmt_hex_u64_upper(x: u64, width: u64) -> str
  push_u64(mut s: str, x: u64)
  push_i64(mut s: str, x: i64)
  push_u64_pad_start(mut s: str, x: u64, width: u64, fill: std.text.Char)
  push_f64_shortest(mut s: str, x: f64)
  push_f64_shortest_compact(mut s: str, x: f64)
```

## Text

- Call them as methods: `s.trim()`. A function that `fails { NotFound }`: `s.find(t) ?? s.len()`. `s[a..b]` is a part, `s.byte(i)` a byte.
- `trim`, `split_whitespace` know only ASCII spaces. `upper`, `lower` map one letter to one letter. Comparing (`<`, `cmp`) goes by bytes.
- On a part of a local, copy first: `s[a..b].clone().replace("x", "")`. Otherwise the result counts as borrowed (`view_escapes`).

```text
std.text:
  len(s: str) -> u64
  is_empty(s: str) -> bool
  byte(s: str, i: u64) -> u8
  char_count(s: str) -> u64
  chars(s: view str) -> std.text.Chars
  char_indices(s: view str) -> std.text.CharIndices
  starts_with(s: str, prefix: str) -> bool
  ends_with(s: str, suffix: str) -> bool
  contains(s: str, needle: str) -> bool
  count(s: str, needle: str) -> u64
  find(s: str, needle: str) -> u64 fails { NotFound }
  find_from(s: str, needle: str, from: u64) -> u64 fails { NotFound }
  rfind(s: str, needle: str) -> u64 fails { NotFound }
  strip_prefix(s: str, prefix: str) -> str fails { NotFound }
  strip_suffix(s: str, suffix: str) -> str fails { NotFound }
  trim(s: str) -> str
  trim_start(s: str) -> str
  trim_end(s: str) -> str
  split(s: str, sep: str) -> Vec<str>
  splitn(s: str, sep: str, n: u64) -> Vec<str>
  split_once(s: str, sep: str) -> std.text.Pair fails { NotFound }
  rsplit_once(s: str, sep: str) -> std.text.Pair fails { NotFound }
  split_whitespace(s: str) -> Vec<str>
  lines(s: str) -> Vec<str>
  join(parts: Vec<str>, sep: str) -> str
  replace(s: str, from: str, to: str) -> str
  repeat(s: str, n: u64) -> str
  upper(s: str) -> str
  lower(s: str) -> str
  ascii_upper_str(s: str) -> str
  ascii_lower_str(s: str) -> str
  eq_ignore_ascii_case(a: str, b: str) -> bool
  cmp(a: str, b: str) -> Ordering
  push(mut s: str, x: str)
  push_byte(mut s: str, b: u8)   traps unless b < 128
  push_char(mut s: str, c: std.text.Char)
  push_scalar(mut s: str, c: u32)
  push_pad_start(mut s: str, x: str, width: u64, fill: std.text.Char)
  push_pad_end(mut s: str, x: str, width: u64, fill: std.text.Char)
  clear(mut s: str)
  with_capacity(cap: u64) -> str
  is_char_boundary(s: str, at: u64) -> bool
  floor_char_boundary(s: str, at: u64) -> u64
  get_view(s: str, from: u64, to: u64) -> Option<view str>
  from_scalar(c: u32) -> str
  from_utf8_lossy(bytes: [u8]) -> str
  from_utf8_slice(bytes: [u8]) -> str fails { Malformed }
```

## One character

- `c` from `s.chars()` is a `std.text.Char`; `let q: u32 = c` gives the number. From a number: `std.text.Char(q)` traps when invalid, `s.push_scalar(q)` does not need it.

```text
std.text:
  is_ascii_digit(b: u8) -> bool
  is_ascii_alpha(b: u8) -> bool
  is_ascii_alnum(b: u8) -> bool
  is_ascii_space(b: u8) -> bool
  is_ascii_upper(b: u8) -> bool
  is_ascii_lower(b: u8) -> bool
  ascii_lower(b: u8) -> u8
  ascii_upper(b: u8) -> u8
  is_alphabetic(c: std.text.Char) -> bool
  is_alphanumeric(c: std.text.Char) -> bool
  is_whitespace(c: std.text.Char) -> bool
  lower_char(c: std.text.Char) -> std.text.Char
  upper_char(c: std.text.Char) -> std.text.Char
```

## Lists (`Vec<T>`)

- `[]`, `[1, 2]`, `[f(a) for a in v if a > 1]`. `v[i]`, `v[a..b]` trap outside the list. `==` compares item by item.
- `sort`, `sort_by`, `sort_by_key` are stable. Closures: `v.sort_by { a, b => b.x.cmp(a.x).then(a.name.cmp(b.name)) }`.

```text
std.Vec:
  new<T>() -> Vec<T>
  with_capacity<T>(cap: u64) -> Vec<T>
  filled<T>(n: u64, move x: T) -> Vec<T>
  from_fn<T>(n: u64, f: |u64| -> T fails E) -> Vec<T> fails E
  len<T>(v: Vec<T>) -> u64
  is_empty<T>(v: Vec<T>) -> bool
  push<T>(mut v: Vec<T>, move x: T)
  pop<T>(mut v: Vec<T>) -> T fails { NotFound }
  try_pop<T>(mut v: Vec<T>) -> Option<T>
  insert<T>(mut v: Vec<T>, i: u64, move x: T) fails { NotFound }
  remove<T>(mut v: Vec<T>, i: u64) -> T fails { NotFound }
  try_remove<T>(mut v: Vec<T>, i: u64) -> Option<T>
  swap_remove<T>(mut v: Vec<T>, i: u64) -> T fails { NotFound }
  swap<T>(mut v: Vec<T>, i: u64, j: u64)
  clear<T>(mut v: Vec<T>)
  truncate<T>(mut v: Vec<T>, len: u64)
  append_move<T>(mut v: Vec<T>, move more: Vec<T>)
  append_copy<T: std.Copy>(mut v: Vec<T>, more: Vec<T>)
  append_cloned<T: std.Clone>(mut v: Vec<T>, more: Vec<T>)
  get<T: std.Clone>(v: Vec<T>, i: u64) -> T fails { NotFound }
  get_cloned<T: std.Clone>(v: Vec<T>, i: u64) -> Option<T>
  get_view<T>(v: Vec<T>, i: u64) -> Option<view T>
  contains<T: std.Eq>(v: Vec<T>, x: T) -> bool
  index_of<T: std.Eq>(v: Vec<T>, x: T) -> u64 fails { NotFound }
  find<T: std.Clone>(v: Vec<T>, pred: |T| -> bool) -> Option<T>
  find_index<T>(v: Vec<T>, pred: (T) -> bool) -> Option<u64>
  binary_search<T: std.Ord>(v: Vec<T>, x: T) -> u64 fails { NotFound }
  any<T>(v: Vec<T>, pred: |T| -> bool) -> bool
  all<T>(v: Vec<T>, pred: |T| -> bool) -> bool
  count<T>(v: Vec<T>, pred: |T| -> bool) -> u64
  map<T, U>(v: Vec<T>, f: |T| -> U) -> Vec<U>
  filter<T: std.Clone>(v: Vec<T>, keep: (T) -> bool) -> Vec<T>
  fold<T, U>(v: Vec<T>, move init: U, f: |U, T| -> U) -> U
  for_each<T>(v: Vec<T>, f: (T) -> ())
  retain<T>(mut v: Vec<T>, keep: |T| -> bool fails E) fails E
  dedup<T: std.Eq>(mut v: Vec<T>)
  reverse<T>(mut v: Vec<T>)
  sort<T: std.Ord>(mut v: Vec<T>)
  sort_unstable<T: std.Ord>(mut v: Vec<T>)
  sort_by<T>(mut v: Vec<T>, cmp: |T, T| -> Ordering fails E) fails E
  sort_by_key<T, K: std.Ord>(mut v: Vec<T>, key: |T| -> K fails E) fails E
  slice<T: std.Clone>(v: Vec<T>, from: u64, to: u64) -> Vec<T>
  view_of<T>(v: Vec<T>) -> [T]
  reserve<T>(mut v: Vec<T>, spare: u64)
```

## Slices (`[T]`)

- What a list parameter is. For `map`, `filter`, `fold`, `contains`: `xs.to_vec()` first, or a loop.

```text
std.slice:
  len<T>(xs: [T]) -> u64
  is_empty<T>(xs: [T]) -> bool
  to_vec<T: std.Clone>(xs: [T]) -> Vec<T>
  any<T>(s: [T], pred: |T| -> bool) -> bool
  all<T>(s: [T], pred: |T| -> bool) -> bool
  find_index<T>(s: [T], pred: |T| -> bool) -> Option<u64>
  partition_point<T>(xs: [T], pred: |T| -> bool fails E) -> u64 fails E
  binary_search_by<T>(xs: [T], cmp: |T| -> Ordering fails E) -> u64 fails { NotFound, E }
  swap<T>(mut xs: [T], i: u64, j: u64)
  sort<T: std.Ord>(mut xs: [T])
  sort_by<T>(mut xs: [T], cmp: |T, T| -> Ordering fails E) fails E
  fill<T: std.Clone>(mut xs: [T], x: T)
  copy_from<T: std.Copy>(mut dst: [T], src: [T]) -> u64
  eq<T: std.Eq>(a: [T], b: [T]) -> bool
  cmp<T: std.Ord>(a: [T], b: [T]) -> Ordering
```

## Maps

- `let m: Map<str, f64> = Map.new()`. Add up: `m.insert(k.clone(), (m.get(k) ?? 0.0) + x)`. Walk: `for (k, v) in m.entries()`.
- `ensure(k, x)` puts `x` there when `k` is missing and returns the index for `values_view_mut()`. Order is that of first insertion. `remove` moves the last entry into the gap, `shift_remove` keeps the order.

```text
std.Map:
  new<K, V>() -> Map<K, V>
  with_capacity<K, V>(n: u64) -> Map<K, V>
  insert<K: std.Eq + std.Hash, V>(mut m: Map<K, V>, move k: K, move v: V)
  get<K: std.Eq + std.Hash, V: std.Clone>(m: Map<K, V>, k: K) -> V fails { NotFound }
  get_cloned<K: std.Eq + std.Hash, V: std.Clone>(m: Map<K, V>, k: K) -> Option<V>
  get_view<K: std.Eq + std.Hash, V>(m: Map<K, V>, k: K) -> Option<view V>
  contains<K: std.Eq + std.Hash, V>(m: Map<K, V>, k: K) -> bool
  remove<K: std.Eq + std.Hash, V>(mut m: Map<K, V>, k: K) -> Option<V>
  shift_remove<K: std.Eq + std.Hash, V>(mut m: Map<K, V>, k: K) -> Option<V>
  len<K, V>(m: Map<K, V>) -> u64
  is_empty<K, V>(m: Map<K, V>) -> bool
  clear<K, V>(mut m: Map<K, V>)
  keys<K: std.Clone, V>(m: Map<K, V>) -> Vec<K>
  values<K, V: std.Clone>(m: Map<K, V>) -> Vec<V>
  entries<K: std.Clone, V: std.Clone>(m: Map<K, V>) -> Vec<(K, V)>
  keys_view<K, V>(m: Map<K, V>) -> [K]
  values_view<K, V>(m: Map<K, V>) -> [V]
  for_each<K, V>(m: Map<K, V>, f: |K, V| -> () fails E) fails E
  modify<K: std.Eq + std.Hash, V>( mut m: Map<K, V>, k: K, f: |mut V| -> () fails E, ) -> bool fails E
  ensure<K: std.Eq + std.Hash, V>(mut m: Map<K, V>, move k: K, move init: V) -> u64
  push_entry<K: std.Eq + std.Hash, T>(mut m: Map<K, Vec<T>>, move k: K, move item: T)
std.Set:
  new<T>() -> Set<T>
  insert<T: std.Eq + std.Hash>(mut s: Set<T>, move x: T) -> bool
  contains<T: std.Eq + std.Hash>(s: Set<T>, x: T) -> bool
  remove<T: std.Eq + std.Hash>(mut s: Set<T>, x: T) -> bool
  shift_remove<T: std.Eq + std.Hash>(mut s: Set<T>, x: T) -> bool
  len<T>(s: Set<T>) -> u64
  items<T: std.Clone>(s: Set<T>) -> Vec<T>
  items_view<T>(s: Set<T>) -> [T]
```

## Options, results, order

- `o ?? d`, `o is .Some(q)`, `let .Some(q) = o else { return }`, `(try f()).ok()`. `a.cmp(b)` works on numbers, floats, `str` and types with `@derive(Ord)`, and gives `.Less`, `.Equal` or `.Greater`; chain with `.then(..)`.

```text
std.Option:
  is_some<T>(o: Option<T>) -> bool
  is_none<T>(o: Option<T>) -> bool
  unwrap_or<T>(move o: Option<T>, move fallback: T) -> T
  map<T, U>(move o: Option<T>, f: |move T| -> U fails E) -> Option<U> fails E
  and_then<T, U>(move o: Option<T>, f: |move T| -> Option<U> fails E) -> Option<U> fails E
  filter<T>(move o: Option<T>, keep: |T| -> bool fails E) -> Option<T> fails E
  ok_or<T, X>(move o: Option<T>, move error: X) -> Result<T, X>
  take<T: std.Storable>(mut o: Option<T>) -> Option<T>
std.Result:
  is_ok<T, E>(r: Result<T, E>) -> bool
  is_err<T, X>(r: Result<T, X>) -> bool
  ok<T, E>(move r: Result<T, E>) -> Option<T>
  err<T, X>(move r: Result<T, X>) -> Option<X>
  unwrap_or<T, X>(move r: Result<T, X>, move fallback: T) -> T
  map<T, X, U>(move r: Result<T, X>, f: |move T| -> U fails E) -> Result<U, X> fails E
std.Ordering:
  reverse(o: Ordering) -> Ordering
  then(o: Ordering, other: Ordering) -> Ordering
std.mem:
  take<T: std.Default + std.Storable>(mut place: T) -> T
  replace<T: std.Storable>(mut place: T, move value: T) -> T
  swap<T: std.Storable>(mut a: T, mut b: T)
```

## Bytes

- `let b: [u8] = s` views the bytes of a text. Build with `Vec<u8>`: `out.push(c)`, then `out.into_str() ?? ""`.

```text
std.Vec:
  push_str(mut v: Vec<u8>, s: str)
  push_bytes(mut v: Vec<u8>, bytes: [u8])
  into_str(move v: Vec<u8>) -> str fails { Malformed }
  to_str(v: Vec<u8>) -> str fails { Malformed }
std.text:
  from_hex(s: str) -> Vec<u8> fails { Malformed }
  to_hex(bs: Vec<u8>) -> str
```

## SIMD

- Lanes: `f64x4 f32x8 u8x32 u64x4 i32x8` and others. `+ - *` work on `simd<f64, 4>`.

```text
std.simd.f64x4:
  splat(x: f64) -> simd<f64, 4>
  load_slice(xs: [f64], at: u64) -> simd<f64, 4>
  store_slice(v: simd<f64, 4>, mut dst: [f64], at: u64)
```
