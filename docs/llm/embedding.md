# Calling Blood code from a program

Answers: how to load Blood code from C, Rust, Python or any language with a C interface, on Linux and on Windows. Blood 0.0.19.

**Seven rules:**

1. **After every call read `blood_cdylib_last_trap()`, on the same thread.** After an overflow or a bad index the call returns 0, which looks like an answer. Non-zero means: throw the result away and use the original.
2. The flag belongs to the thread, and **the next good call clears it.** Reading it once after ten calls misses a trap in the first nine. To check a group once, give each function `mut done: [u32]`, end it with `done[0] += 1`, and compare the count with the number of calls.
3. **After a trap stop using the port.** The memory that call owned is lost each time (about 8 kB for an 8 kB list).
4. **On Windows never unload the DLL** (`FreeLibrary`, dropping a Rust `Library`). Once a live thread has used Blood's heap, unloading ends the process with 0xC0000005. Load once, keep it for the life of the process.
5. **Running out of stack ends the process** on both systems, without a flag. No recursion in the port, and call it on a thread whose stack size you chose.
6. An endless loop never returns. `@budget(max_steps: N)` stops it with a trap, and made loops 3 to 3.5 times slower.
7. Batch. A call costs 5 to 11 ns with the trap check. For tiny functions send hundreds of cases per call; send numbers rather than text and records with text.

Keep the original in the program: use it when the library does not load, the CPU has no AVX2 (`x86-64-v3`), a start-up check with known answers fails, or a trap was seen.

## Two ways in

| | Use it when |
|---|---|
| `ba_call` in the library that `blood-anything build` leaves in `DIR/.work/` | the types hold text, lists or records. It takes packed little-endian bytes |
| your own `@export` function | the data is plain numbers and flat structs: no packing, fastest |

`uint64_t ba_call(uint64_t count, const uint8_t *in, size_t in_len, uint8_t *out, size_t out_len)` answers `count` cases, arguments one after the other: integers and floats in
their size, `bool` one byte, text and lists a `u32` length and then the content, an optional value one byte 0 or 1 and then the value, a record its fields in order.
It returns the bytes it needs; when that is more than `out_len`, nothing was written: call again with more room. `UINT64_MAX`: the input could not be read.

The whole way in Python, for `(total: u64, people: u32) -> [u64]`:

```python
import ctypes, struct

lib = ctypes.CDLL("split/.work/libbridge.so")                 # Windows: bridge.dll there, with its full path
lib.ba_call.restype = ctypes.c_uint64
lib.ba_call.argtypes = [ctypes.c_uint64, ctypes.c_char_p, ctypes.c_size_t, ctypes.c_char_p, ctypes.c_size_t]

def split(total, people):
    data = struct.pack("<QI", total, people)                  # the arguments, one after the other
    out = ctypes.create_string_buffer(4 + 8 * people)         # room for a list: its length as u32, then its items
    size = lib.ba_call(1, data, len(data), out, len(out))
    if lib.blood_cdylib_last_trap():
        raise RuntimeError("split trapped")
    if size > len(out):                                       # too little room, or the input could not be read
        raise RuntimeError("no answer")
    count, = struct.unpack_from("<I", out)
    return list(struct.unpack_from(f"<{count}Q", out, 4))
```

## Your own export

`examples/embed` has all of this, and `examples/embed/run.sh` runs it. `package.blood` must name the symbols:

```text
Package {
    name: "embed"
    src: "src"
    caps: []
    ffi: Ffi { symbols: ["embed_*"] }
}
```

```blood file=examples/embed/src/embed.blood
namespace embed

@repr(C) @derive(Copy)
pub struct Mod { pub value: f64, pub kind: u32, pub flags: u32 }

/// One call answers many cases: `starts` says where each case begins in `mods`, `out` gets one number per case.
@export("embed_totals")
pub fn totals(mods: [Mod], starts: [u64], mut out: [f64]) -> u64 {
    for i in 0..starts.len() {
        let end = if i + 1 < starts.len() { starts[i + 1] } else { mods.len() }
        let sum: f64 = 0.0
        for m in mods[starts[i]..end] { if m.kind == 1 { sum += m.value } }
        out[i] = 100.0 * (1.0 + sum / 100.0)
    }
    starts.len()
}

test "two cases in one call" {
    let mods: Vec<Mod> = [Mod { value: 50.0, kind: 1, flags: 0 }, Mod { value: 9.0, kind: 2, flags: 0 }, Mod { value: 20.0, kind: 1, flags: 0 }]
    let out: Vec<f64> = [0.0, 0.0]
    assert totals(mods, [0, 2], mut out) == 2 && out[0] == 150.0 && out[1] == 120.0
}
```

```sh
blood build embed --emit cdylib --emit-header embed.h -o libembed.so
clang -O2 call.c -o call ./libembed.so
```

```c
#include <stdio.h>
#include "embed.h"

int main(void) {
    embed_Mod mods[] = {{50.0, 1, 0}, {9.0, 2, 0}, {20.0, 1, 0}};
    uint64_t starts[] = {0, 2}, bad[] = {9};
    double out[2];
    embed_totals(mods, 3, starts, 2, out, 2);
    if (blood_cdylib_last_trap()) return 1;               /* after every call, on the same thread */
    printf("%g %g\n", out[0], out[1]);
    embed_totals(mods, 3, bad, 1, out, 2);                /* a range outside the list */
    if (blood_cdylib_last_trap()) printf("trapped: %s\n", blood_last_trap_msg());
    return 0;
}
```

It prints `150 120` and `trapped: trap: bounds_check in embed:embed.totals at src/embed.blood:12`.

- **Only other languages and tests can call an `@export` function.** Other Blood functions get `service_wiring`: put the work in a plain function and let the export call it.
- An exported function has no `fails`, no `needs` and no type parameters. `[T]` becomes pointer and length, `mut [T]` a writable pointer and length, `@repr(C) @derive(Copy)` structs pass as they are. It cannot return a list: write into `mut out: [T]`.
- `mut` ranges must not overlap other arguments, or the call traps. `(NULL, 0)` is an empty list, `(NULL, n)` traps.
- Threads your program started may call without preparation. 16 threads at once gave no wrong answer.
- A gate PASS covers the port function, not a new export around it. Compare the export with the original on the recorded inputs as well.
- From LuaJIT use `ffi.load` and `ffi.new` arrays; return `f64`, `i32` or `u32`, because 64-bit integers become boxed values there.

In Rust with `libloading`:

```rust
type Totals = unsafe extern "C" fn(*const Mod, usize, *const u64, usize, *mut f64, usize) -> u64;
type Trap = unsafe extern "C" fn() -> i32;
let lib: &'static Library = Box::leak(Box::new(unsafe { Library::new(path)? }));      // never unloaded
let (totals, trap) = unsafe { (*lib.get::<Totals>(b"embed_totals")?, *lib.get::<Trap>(b"blood_cdylib_last_trap")?) };
unsafe { totals(mods.as_ptr(), mods.len(), starts.as_ptr(), starts.len(), out.as_mut_ptr(), out.len()) };
if unsafe { trap() } != 0 { return original(input) }
```

## Windows

Two ways, in [windows.md](windows.md): a native compiler that you link once, or the one below. Linux writes Windows code; the PC links it and needs neither Blood nor LLVM, only the Visual Studio C++ Build Tools and a Windows SDK.

```text
linux$    blood-anything -C DIR build --windows bundle
windows>  blood-anything -C DIR gate --bundle bundle
```

For your own export, on Linux and then in a Windows prompt:

```text
blood build --emit-ir embed --cdylib --target x86_64-pc-windows-msvc -o ir
clang -c -O2 -Wno-override-module -fms-runtime-lib=dll --target=x86_64-pc-windows-msvc ir/X.ll -o obj/X.obj      (each file in ir)

link /NOLOGO /DLL /MACHINE:X64 /NODEFAULTLIB:libcmt /OUT:embed.dll obj\*.obj msvcrt.lib ucrt.lib vcruntime.lib ^
     legacy_stdio_definitions.lib kernel32.lib synchronization.lib bcrypt.lib ws2_32.lib
```

The DLL needs `VCRUNTIME140.dll` and the Universal C Runtime. Trap messages on Windows carry no file and line: repeat the input on Linux to see them.

## Node and browsers: WebAssembly

The same exports, one file, nothing to install. `examples/closest` is complete: `closest.mjs` calls it, and `compare.py` checks it against a plain Python version.

```sh
blood build closest --target wasm32-unknown-unknown --emit cdylib -o closest.wasm
```

It needs `wasm-ld`, which comes with LLVM. `BLOOD_WASM_LD` names it when it is not on PATH; setting `BLOOD_CC` is not enough. Clang 19, 20 and 21 work, and **Clang 18 fails** ("expected type" at `getelementptr nuw`), although it is enough for everything else.

```js
const module = new WebAssembly.Module(readFileSync("closest.wasm"));
const { exports: blood } = new WebAssembly.Instance(module);      // no imports needed
blood.__wasm_call_ctors();                                        // once
const address = blood.blood_alloc(bytes.length, 16) >>> 0;        // 0 means no memory
new Uint8Array(blood.memory.buffer, address, bytes.length).set(bytes);
const status = blood.my_export(address, bytes.length);
blood.blood_free(address, bytes.length);
```

- **A trap throws** `WebAssembly.RuntimeError` instead of returning 0, and there is no `blood_cdylib_last_trap`. The call stopped halfway: make a new instance.
- Make a new view on `memory.buffer` after every call. When the memory grows, the old one is empty.
- JavaScript reads `u32` as a signed number: write `result >>> 0`. `u64` is a `BigInt`. A `-1` or `NaN` you pass in silently becomes another number, so check it before the call.
- Tested with Node 26 on Windows. Not tested: browsers.
