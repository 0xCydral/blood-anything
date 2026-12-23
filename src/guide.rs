//! `guide`: the pages for coding agents, printed from the program itself, so they are found without the repository.

use crate::{Res, usage};

const PAGES: [(&str, &str, &str); 21] = [
    ("agents", "start here: the loop, ten rules, which page answers what", include_str!("../AGENTS.md")),
    ("skill", "write anything new in Blood: one page to start", include_str!("../skills/blood/SKILL.md")),
    ("new", "from an idea to a tested program", include_str!("../docs/llm/new.md")),
    ("blood", "the language: right and wrong side by side", include_str!("../docs/llm/blood.md")),
    ("porting", "steps, settings, how languages differ", include_str!("../docs/llm/porting.md")),
    ("python", "from Python to Blood", include_str!("../docs/llm/from-python.md")),
    ("javascript", "from JavaScript and TypeScript to Blood", include_str!("../docs/llm/from-javascript.md")),
    ("lua", "from Lua and LuaJIT to Blood", include_str!("../docs/llm/from-lua.md")),
    ("rust", "from Rust to Blood", include_str!("../docs/llm/from-rust.md")),
    ("c", "from C to Blood", include_str!("../docs/llm/from-c.md")),
    ("go", "from Go to Blood", include_str!("../docs/llm/from-go.md")),
    ("example", "a full port, from the original to PASS", include_str!("../docs/llm/example.md")),
    ("more", "views and moves in detail, SIMD, threads, files", include_str!("../docs/llm/more.md")),
    ("errors", "what a compiler code or a trap means, and the fix", include_str!("../docs/llm/errors.md")),
    ("std", "exact signatures of the standard library", include_str!("../docs/llm/std.md")),
    ("output", "what each command prints, the --json object, causes and next", include_str!("../docs/llm/output.md")),
    ("windows", "from a Linux build to a checked DLL on Windows, in five commands", include_str!("../docs/llm/windows.md")),
    ("embedding", "calling a finished port from a program", include_str!("../docs/llm/embedding.md")),
    ("float_text", "Blood code: floats as text like Python, JavaScript, C, Lua, Go and Rust", include_str!("../recipes/float_text.blood")),
    ("text_rules", "Blood code: trim, length and order of text like Python and JavaScript", include_str!("../recipes/text_rules.blood")),
    ("original_py", "a complete original in Python behind the line protocol", include_str!("../examples/basket/original.py")),
];

pub fn page(topic: Option<&str>) -> Res<String> {
    let list: String = PAGES.iter().map(|(name, what, _)| format!("\n  blood-anything guide {name:<11} {what}")).collect();
    match topic {
        None => Ok(format!("Pages for coding agents:{list}")),
        Some(t) => PAGES.iter().find(|p| p.0 == t).map(|p| p.2.trim_end().to_string()).ok_or_else(|| usage(format!("no page `{t}`; there are{list}"))),
    }
}
