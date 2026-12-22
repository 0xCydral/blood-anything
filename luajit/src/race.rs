//! `race LIBRARY`: the same modifier sums in LuaJIT, Blood and Rust, in one process.

use mlua::{Function, Lua, LuaOptions, StdLib, Table};
use std::time::Instant;

#[repr(C)]
pub struct Mod {
    value: f64,
    div: f64,
    flags: u64,
    keywords: u64,
    var: u32,
    kind: u8,
    tag: u8,
}

#[repr(C)]
pub struct Setup {
    flags: u64,
    keywords: u64,
}

fn stat_total(mods: &[Mod], flags: u64, keywords: u64, conditions: &[bool], multipliers: &[f64]) -> f64 {
    const MATCH_ALL: u64 = 0x4000_0000;
    let (mut base, mut inc, mut more) = (0.0, 0.0, 1.0);
    for m in mods {
        let masked = m.keywords & (0x1F_FFFF_FFFF_FFFF ^ MATCH_ALL);
        let keyword = if m.keywords & MATCH_ALL != 0 { keywords & masked == masked } else { masked == 0 || keywords & masked != 0 };
        if m.kind == 0 || flags & m.flags != m.flags || !keyword {
            continue;
        }
        let at = m.var as usize;
        let value = match m.tag {
            0 => m.value,
            3 => m.value * (multipliers.get(at).copied().unwrap_or(0.0) / m.div + 0.0001).floor(),
            t => if conditions.get(at).copied().unwrap_or(false) == (t == 2) { 0.0 } else { m.value },
        };
        match m.kind {
            1 => base += value,
            2 => inc += value,
            _ => more *= 1.0 + value / 100.0,
        }
    }
    base * (1.0 + inc / 100.0) * ((more * 100.0 + 0.5).floor() / 100.0)
}

#[allow(clippy::too_many_arguments)]
unsafe extern "C" fn totals(
    mods: *const Mod, mods_len: usize, starts: *const u32, starts_len: usize, setups: *const Setup, setups_len: usize,
    conditions: *const bool, conditions_len: usize, multipliers: *const f64, multipliers_len: usize, out: *mut f64, out_len: usize,
) -> u64 {
    // SAFETY: race.lua passes arrays it owns with their real lengths, and `out` overlaps none of them.
    let (mods, starts, setups, conditions, multipliers, out) = unsafe {
        use std::slice::{from_raw_parts as r, from_raw_parts_mut as w};
        (r(mods, mods_len), r(starts, starts_len), r(setups, setups_len), r(conditions, conditions_len), r(multipliers, multipliers_len), w(out, out_len))
    };
    let mut n = 0;
    for s in setups {
        for pair in starts.windows(2) {
            out[n] = stat_total(&mods[pair[0] as usize..pair[1] as usize], s.flags, s.keywords, conditions, multipliers);
            n += 1;
        }
    }
    n as u64
}

const ROUNDS: usize = 11;
const ROUND_NS: f64 = 15e6;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let lib = std::env::args().nth(1).ok_or("usage: race LIBRARY (from the luajit folder)")?;
    const DBS: usize = 16;
    const STATS: usize = 20;
    const SETUPS: usize = 3;
    println!("{DBS} databases in turn, {STATS} stats x {SETUPS} skill setups = {} totals per call, median of {ROUNDS} rounds", STATS * SETUPS);
    for (mods, tagged) in [(200, 0.0), (200, 0.3), (1000, 0.0), (1000, 0.3)] {
        // SAFETY: the script is ours, and it needs `ffi` and `jit`.
        let lua = unsafe { Lua::unsafe_new_with(StdLib::ALL, LuaOptions::default()) };
        lua.load("package.path = './?.lua;' .. package.path").exec()?;
        let rust = mlua::LightUserData(totals as *mut std::ffi::c_void);
        let (ways, check): (Table, Function) = lua
            .load(std::fs::read_to_string("race.lua")?)
            .set_name("race.lua")
            .call((lib.as_str(), rust, DBS, STATS, SETUPS, mods, tagged, 7))?;
        let checked: u64 = check.call(())?;
        let runs = ways.sequence_values::<Table>().map(|w| w.and_then(|w| Ok((w.get::<String>(1)?, w.get::<Function>(2)?)))).collect::<mlua::Result<Vec<_>>>()?;
        let time = |run: &Function, reps: u64| -> mlua::Result<f64> {
            let t = Instant::now();
            run.call::<()>(reps)?;
            Ok(t.elapsed().as_nanos() as f64 / reps as f64)
        };
        let mut reps = Vec::new();
        for (_, run) in &runs {
            // Long enough for LuaJIT to compile everything it is going to compile.
            let start = Instant::now();
            while start.elapsed().as_millis() < 150 {
                run.call::<()>(200)?;
            }
            reps.push((ROUND_NS / time(run, 200)?).max(1.0) as u64);
        }
        let mut ns = vec![Vec::new(); runs.len()];
        for _ in 0..ROUNDS {
            for (i, (_, run)) in runs.iter().enumerate() {
                ns[i].push(time(run, reps[i])?);
            }
        }
        // The same tables with the compiler off, for code that LuaJIT never gets to compile.
        lua.load("jit.off(); jit.flush()").exec()?;
        let mut slow: Vec<f64> = (0..5).map(|_| time(&runs[0].1, 40)).collect::<mlua::Result<_>>()?;
        slow.sort_by(f64::total_cmp);
        println!("\n{mods} modifiers, {:.0}% with a condition or multiplier; all ways gave the same bits for {checked} totals", tagged * 100.0);
        ns.iter_mut().for_each(|v| v.sort_by(f64::total_cmp));
        let first = ns[0][ROUNDS / 2];
        println!("  {:<46} {:>9.2} us  {:>6.2}x", "LuaJIT with its compiler off, tables", slow[2] / 1000.0, first / slow[2]);
        for ((name, _), v) in runs.iter().zip(&ns) {
            let m = v[ROUNDS / 2];
            println!("  {name:<46} {:>9.2} us  {:>6.2}x   ({:.2} to {:.2})", m / 1000.0, first / m, v[0] / 1000.0, v[ROUNDS - 1] / 1000.0);
        }
    }
    Ok(())
}
