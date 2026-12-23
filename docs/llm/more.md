# Blood beyond a plain port

Answers: views and moves in detail, SIMD, threads. Blood 0.0.19. Read [blood.md](blood.md) first. Whole programs, files and the network: [new.md](new.md).

## Views and moves

- Return a borrowed part as `-> view str` or `-> [T]`; the caller cannot change the source while it uses the result. Fields can hold `view str`.
- `for a in move v` gives owned items. `std.mem.take(mut a)` empties a place and returns the value. `std.mem.replace(mut a, move b)` swaps it.
- Move a field out only from a struct you own. From an element: `.clone()`.

## SIMD

```blood
fn dot(a: [f64], b: [f64]) -> f64 {
    let n = std.num.min(a.len(), b.len())
    let sum: simd<f64, 4> = std.simd.f64x4.splat(0.0)
    let i: u64 = 0
    while i + 4 <= n {
        sum = sum + std.simd.f64x4.load_slice(a, i) * std.simd.f64x4.load_slice(b, i)
        i += 4
    }
    let rest = sum.reduce_add()
    while i < n {
        rest += a[i] * b[i]
        i += 1
    }
    rest
}

test "dot adds the tail" { assert dot([1.0, 2.0, 3.0, 4.0, 5.0], [1.0, 1.0, 1.0, 1.0, 1.0]) == 15.0 }
```

SIMD adds floats in another order, so it changes the last bits. With `"floats": "exact"` keep the plain loop. The compiler never reorders float operations itself.

## Services: files, printing, threads

A port for `blood-anything` has `caps: []` and needs none of this.

```blood
fn doubled(xs: Vec<u64>) -> Vec<u64> needs { std.tasks.Tasks } { std.tasks.par_map(xs, { q => q * 2 }) }

test "threads" {
    provide { std.tasks.PoolTasks } { assert doubled([1, 2])[1] == 4 }
}

pub fn main() -> u8 needs { std.sys.Stdio } fails { std.sys.IoError } {
    std.sys.Stdio.write_out("hello\n")?
    0
}
```

- Files, clock, network, printing and threads are services: `needs { .. }` on every function on the way, `provide { .. }` in a test. `main` with `needs { std.sys.Host }` has all but threads: those it must provide itself, `provide { std.tasks.PoolTasks } { .. }`. A helper cannot provide them. `package.blood`: `caps: []` forbids them all.
- From C: `@export("name") pub fn ..` and `ffi: Ffi { symbols: ["name"] }` in `package.blood`, then `blood build PKG --emit cdylib --emit-header out.h -o lib.so`. See [embedding.md](embedding.md).
