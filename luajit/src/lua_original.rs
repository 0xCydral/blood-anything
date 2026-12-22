//! Lets a Lua file speak the tool's protocol through LuaJIT: `lua-original FILE.lua`.
//!
//! The file returns a table with `prepare(args...)`, which is not timed, and `answer(prepared)`.

use mlua::{Function, Lua, LuaOptions, StdLib, Table, Value, Variadic};
use serde_json::{Value as Json, json};
use std::io::{BufRead, Write};
use std::time::Instant;

fn to_lua(lua: &Lua, j: &Json) -> mlua::Result<Value> {
    Ok(match j {
        Json::Null => Value::Nil,
        Json::Bool(b) => Value::Boolean(*b),
        Json::Number(n) => Value::Number(n.as_f64().unwrap_or(f64::NAN)),
        Json::String(s) => Value::String(lua.create_string(s)?),
        Json::Array(a) => {
            let t = lua.create_table()?;
            for (i, x) in a.iter().enumerate() {
                t.raw_set(i + 1, to_lua(lua, x)?)?;
            }
            Value::Table(t)
        }
        Json::Object(o) => {
            let t = lua.create_table()?;
            for (k, x) in o {
                t.raw_set(k.as_str(), to_lua(lua, x)?)?;
            }
            Value::Table(t)
        }
    })
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let file = std::env::args().nth(1).ok_or("usage: lua-original FILE.lua")?;
    // SAFETY: the script is the user's own program; `ffi` and `jit` are part of what it may use.
    let lua = unsafe { Lua::unsafe_new_with(StdLib::ALL, LuaOptions::default()) };
    lua.load("package.path = './?.lua;../?.lua;' .. package.path").exec()?;
    let module: Table = lua.load(std::fs::read_to_string(&file)?).set_name(&file).eval()?;
    let (prepare, answer): (Function, Function) = (module.get("prepare")?, module.get("answer")?);
    let bench: Function = lua
        .load("local answer = ... ; return function(cases, reps) local x = 0; for _ = 1, reps do for i = 1, #cases do x = x + answer(cases[i]) end end return x end")
        .call(answer.clone())?;
    let ready = |args: &Json| -> mlua::Result<Value> {
        let args = args.as_array().into_iter().flatten().map(|a| to_lua(&lua, a)).collect::<mlua::Result<Variadic<Value>>>()?;
        prepare.call(args)
    };
    let mut out = std::io::stdout().lock();
    for line in std::io::stdin().lock().lines() {
        let request: Json = serde_json::from_str(&line?)?;
        let reply = if let Some(cases) = request["bench"].as_array() {
            let list = lua.create_table()?;
            for (i, c) in cases.iter().enumerate() {
                list.raw_set(i + 1, ready(c)?)?;
            }
            let start = Instant::now();
            let x: f64 = bench.call((list, request["reps"].as_u64()))?;
            let ns = start.elapsed().as_nanos() as u64;
            std::hint::black_box(x);
            json!({"ns": ns})
        } else {
            let x: f64 = answer.call(ready(&request["args"])?)?;
            json!({"ok": if x.is_finite() { json!(x) } else if x.is_nan() { json!("NaN") } else { json!(if x > 0.0 { "Infinity" } else { "-Infinity" }) }})
        };
        writeln!(out, "{reply}")?;
        out.flush()?;
    }
    Ok(())
}
