//! `guide`: the pages for coding agents, printed from the program itself, so they are found without the repository.

use crate::{Res, usage};

const PAGES: [(&str, &str, &str); 8] = [
    ("agents", "start here: the loop, ten rules, which page answers what", include_str!("../AGENTS.md")),
    ("blood", "the language: right and wrong side by side", include_str!("../docs/llm/blood.md")),
    ("porting", "steps, how languages differ, a full example", include_str!("../docs/llm/porting.md")),
    ("errors", "what a compiler code or a trap means, and the fix", include_str!("../docs/llm/errors.md")),
    ("std", "exact signatures of the standard library", include_str!("../docs/llm/std.md")),
    ("embedding", "calling a finished port from a program", include_str!("../docs/llm/embedding.md")),
    ("float_text", "Blood code: floats as text like Python, JavaScript, C, Lua, Go and Rust", include_str!("../recipes/float_text.blood")),
    ("original_py", "a complete original in Python behind the line protocol", include_str!("../examples/basket/original.py")),
];

pub fn print(topic: Option<&str>) -> Res<()> {
    let list = || PAGES.iter().map(|(name, what, _)| format!("  blood-anything guide {name:<11} {what}\n")).collect::<String>();
    match topic {
        None => print!("Pages for coding agents:\n{}", list()),
        Some(t) => match PAGES.iter().find(|p| p.0 == t) {
            Some(page) => print!("{}", page.2),
            None => return Err(usage(format!("no page `{t}`; there are\n{}", list()))),
        },
    }
    Ok(())
}
