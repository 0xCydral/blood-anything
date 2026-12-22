//! Calls the plain exports of `examples/trap_probe` from Rust.
//!
//! `trap_probe LIB` times calls and survives traps; `LIB deep N` tries to exhaust the stack; `LIB end WHAT HOW`
//! shows whether the process survives its end; `LIB threads` calls from many threads.

use libloading::{Library, Symbol};
use std::ffi::{CStr, c_char};
use std::hint::black_box;
use std::time::Instant;

type Trap = unsafe extern "C" fn() -> i32;
type Text = unsafe extern "C" fn() -> *const c_char;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    let path = args.get(1).ok_or("usage: trap_probe LIB [deep N]")?;
    // SAFETY: the signatures below are the ones in the library's generated C header.
    unsafe {
        let lib = Library::new(path)?;
        let add: Symbol<unsafe extern "C" fn(u64, u64) -> u64> = lib.get(b"probe_add\0")?;
        let sum: Symbol<unsafe extern "C" fn(*const f64, usize) -> f64> = lib.get(b"probe_sum\0")?;
        let index: Symbol<unsafe extern "C" fn(*const f64, usize, u64) -> f64> = lib.get(b"probe_index\0")?;
        let divide: Symbol<unsafe extern "C" fn(u64, u64) -> u64> = lib.get(b"probe_divide\0")?;
        let with_heap: Symbol<unsafe extern "C" fn(u64) -> u64> = lib.get(b"probe_trap_with_heap\0")?;
        let deep: Symbol<unsafe extern "C" fn(u64) -> u64> = lib.get(b"probe_deep\0")?;
        let heap: Symbol<unsafe extern "C" fn(u64) -> u64> = lib.get(b"probe_heap\0")?;
        let enter: Symbol<Trap> = lib.get(b"blood_thread_enter\0")?;
        let leave: Symbol<unsafe extern "C" fn()> = lib.get(b"blood_thread_leave\0")?;
        let trapped: Symbol<Trap> = lib.get(b"blood_cdylib_last_trap\0")?;
        let code: Symbol<Trap> = lib.get(b"blood_last_trap_code\0")?;
        let text: Symbol<Text> = lib.get(b"blood_last_trap_msg\0")?;
        let state = || {
            let p = text();
            let msg = if p.is_null() { "".into() } else { CStr::from_ptr(p).to_string_lossy() };
            format!("trapped={} code={} message={:?}", trapped(), code(), msg.lines().next().unwrap_or(""))
        };

        // `trap_probe LIB end WHAT HOW`: does the process survive the end after WHAT, when the library is unloaded or kept?
        if args.get(2).is_some_and(|a| a == "end") {
            let (what, how) = (args.get(3).map_or("", String::as_str), args.get(4).map_or("", String::as_str));
            let (add_fn, heap_fn) = (*add, *with_heap);
            match what {
                "call" => _ = black_box(add(1, 2)),
                "trap" => _ = black_box(add(u64::MAX, 1)),
                "heap" => _ = black_box(heap(1000)),
                "heap-trap" => _ = black_box(with_heap(1000)),
                "heap-leave" => {
                    enter();
                    black_box(heap(1000));
                    leave();
                }
                "thread-call" => _ = std::thread::spawn(move || add_fn(1, 2)).join(),
                "thread-trap" => _ = std::thread::spawn(move || add_fn(u64::MAX, 1)).join(),
                "thread-heap" => _ = std::thread::spawn(move || heap_fn(1000)).join(),
                _ => {}
            }
            if how == "keep" {
                std::mem::forget(lib);
            }
            return Ok(());
        }
        if args.get(2).is_some_and(|a| a == "threads") {
            // One thread in eight only traps; the others must never see its flag or a wrong sum.
            let (heap_fn, add_fn, trap_fn) = (*heap, *add, *trapped);
            let threads: Vec<_> = (0..16u64).map(|t| std::thread::spawn(move || {
                (0..100_000u64).filter(|i| {
                    if t % 8 == 0 { add_fn(u64::MAX, 1) != 0 || trap_fn() != 1 } else { let n = (t * 7 + i) % 500; heap_fn(n) != n * n.saturating_sub(1) / 2 || trap_fn() != 0 }
                }).count()
            })).collect();
            let mut wrong = 0;
            for t in threads { wrong += t.join().map_err(|_| "a thread died")?; }
            println!("16 threads at once, 100,000 calls each: {wrong} wrong answers or flags");
            for hooks in [false, true] {
                let (enter_fn, leave_fn) = (*enter, *leave);
                println!("before 5,000 short threads (enter and leave: {hooks}) the process is alive{}", memory());
                for _ in 0..5_000 {
                    std::thread::spawn(move || {
                        if hooks { enter_fn(); }
                        black_box(heap_fn(1000));
                        if hooks { leave_fn(); }
                    }).join().map_err(|_| "a thread died")?;
                }
                println!("after them the process is alive{}", memory());
            }
            std::mem::forget(lib);
            return Ok(());
        }
        if let Some(n) = args.get(3) {
            println!("deep({n}) returned {}; {}", deep(n.parse()?), state());
            println!("process still alive; add(2, 3) = {}", add(2, 3));
            return Ok(());
        }

        let xs = [1.0, 2.0, 3.5];
        println!("add(2, 3) = {}; {}", add(2, 3), state());
        println!("sum = {}; {}", sum(xs.as_ptr(), 3), state());
        println!("overflow: add(MAX, 1) = {}; {}", add(u64::MAX, 1), state());
        println!("bounds: index(3 items, 9) = {}; {}", index(xs.as_ptr(), 3, 9), state());
        println!("division: divide(1, 0) = {}; {}", divide(1, 0), state());
        println!("after the traps: add(2, 3) = {}; {}", add(2, 3), state());

        let add_fn = *add;
        let trap_fn = *trapped;
        let other = std::thread::spawn(move || (add_fn(u64::MAX, 1), trap_fn())).join().map_err(|_| "thread died")?;
        println!("on another thread: result {}, trapped={}; this thread: trapped={}", other.0, other.1, trapped());

        let best = |reps: u32, f: &mut dyn FnMut(u32)| {
            let mut ns: Vec<f64> = (0..11).map(|_| { let t = Instant::now(); f(reps); t.elapsed().as_nanos() as f64 / f64::from(reps) }).collect();
            ns.sort_by(f64::total_cmp);
            ns[5]
        };
        println!("one add call: {:.2} ns", best(5_000_000, &mut |r| for i in 0..r { black_box(add(u64::from(i), 1)); }));
        println!("the same with the trap check after it: {:.2} ns", best(5_000_000, &mut |r| for i in 0..r { black_box((add(u64::from(i), 1), trapped())); }));
        for n in [1usize, 16, 256, 4096] {
            let v = vec![1.25; n];
            let ns = best((2_000_000 / n as u32).max(500), &mut |r| for _ in 0..r { black_box(sum(black_box(v.as_ptr()), n)); });
            println!("sum of {n} floats: {ns:.1} ns, {:.2} ns per float", ns / n as f64);
        }
        println!("a call that traps: {:.0} ns", best(20_000, &mut |r| for _ in 0..r { black_box(add(u64::MAX, 1)); }));
        println!("a call that traps while it owns 8 kB: {:.0} ns", best(2_000, &mut |r| for _ in 0..r { black_box(with_heap(1000)); }));
        println!("before the next line the process is alive{}", memory());
        for _ in 0..20_000 { black_box(with_heap(1000)); }
        println!("20,000 more such traps later the process is alive{}", memory());
        // Unloading it here ends a Windows process with an access violation; see `end`.
        std::mem::forget(lib);
    }
    Ok(())
}

#[cfg(target_os = "linux")]
fn memory() -> String {
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    status.lines().find(|l| l.starts_with("VmRSS")).map_or(String::new(), |l| format!(" and uses {}", l.replace("VmRSS:", "").trim()))
}

#[cfg(not(target_os = "linux"))]
fn memory() -> String {
    let out = std::process::Command::new("tasklist").args(["/FI", &format!("PID eq {}", std::process::id()), "/FO", "CSV", "/NH"]).output();
    out.map(|o| format!(" and uses {}", String::from_utf8_lossy(&o.stdout).trim())).unwrap_or_default()
}
