# From Lua to Blood

Answers: you have this in Lua, write that in Blood. Blood 0.0.19. General steps: [porting.md](porting.md).
Names in cells: `x y: f64`, `n k: u64`, `i j: i64`, `w: u32`, `c: u8`, `b: bool`, `s t: str`, `v: Vec<u64>`, `fs: Vec<f64>`, `names: Vec<str>`, `o: Option<u64>`, `m: Map<str, u64>`, `ps: Vec<P>`.

<!-- check right=2 -->
| Lua | Blood |
|---|---|
| a number | `f64`; an index or count is `u64`. Lua lists start at 1, Blood's at 0 |
| `a % b`, `math.floor(x)` | `lua_mod(x, y)` below, `x.floor()` |
| `math.floor(x + 0.5)` | `(x + 0.5).floor()`; keep it, `round()` differs |
| `math.max(a, b)`, `math.min(a, b)` | LuaJIT: `if x > y { x } else { y }`, `if x < y { x } else { y }`. Lua 5.1: `if y > x { y } else { x }`, `if y < x { y } else { x }`. They differ for NaN and `-0.0` |
| `x ^ 2` | `x.pow(2.0)` |
| `#t`, `t[#t + 1] = a`, `table.remove(t)` | `v.len()`, `v.push(n)`, `v.try_pop()` |
| `for i, a in ipairs(t)` | `for a in v { show("$a") }`; `ipairs` stops at the first `nil` |
| `x or 0` where x may be nil | `o ?? 0`; `false or 0` is also 0 |
| `c and a or b` | `if b { x } else { y }`; takes `b` too when `a` is nil or false |
| `if x then` | `if o is .Some(q) { show("$q") }`; 0 and `""` count as true |
| `s .. t`, `#s`, `s:sub(2, 3)` | `"$s$t"`, `s.len()`, `s[1..std.num.min(s.len(), 3)]` |
| `s:byte(1)`, `s:rep(2)` | `s.byte(0)`, `s.repeat(2)` |
| `tostring(x)`, `s .. x` | `c_g(x, 14)` from the recipe, about 0.1 µs each; a count or index is faster as an integer, `"$n"` |
| `string.format("%.2f", x)` | `std.text.fmt_f64_fixed_ties_even(x, 2)` |
| `bit.band(a, b)` | `let q: i32 = 6; q & 3`; the result is a signed 32-bit number |
| a table as a record | a struct; a field that may be nil is `Option<T>` |
| `table.concat(t, ",")` | `std.text.join(names, ",")` |

## Helpers to copy

```blood
/// Lua 5.1 and LuaJIT: a % b
fn lua_mod(a: f64, b: f64) -> f64 { a - (a / b).floor() * b }

test "helpers" {
    assert lua_mod(5.3, 0.1) == 0.099999999999999645 && lua_mod(5.0, std.f64.INFINITY).is_nan()
}
```
