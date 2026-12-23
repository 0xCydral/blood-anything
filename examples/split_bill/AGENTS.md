# split_bill

New code in Blood, checked by `blood-anything`. `blood-anything next` always says the one thing to do now. `blood-anything guide new` explains every step, `guide skill` and `guide blood` teach the language: read them first, Blood is not Rust.

1. Write `examples.jsonl`: at least five lines `{"args": [..], "ok": .., "why": "how you know"}`. Work the answers out by hand, never by running the code.
2. Write `rules.blood`: `pub fn rule_..(the arguments, answer) -> bool`, for what must hold for every input.
3. `blood-anything lock`. The code is still empty, so at least five examples must fail now.
4. Write the code in `src/split_bill.blood`, then `blood-anything build`, `diff` (the examples) and `fuzz` (the rules on fresh inputs).
5. `blood-anything gate`. Only its PASS counts. When it shows an input that nothing covers, work out the answer by hand and add it. Never delete error handling for a PASS.

The code may only calculate; a program may also use `std.sys.Fs`, `std.sys.Stdio` and `std.sys.Env`, named one by one in `needs`, not `std.sys.Host`.
A program gets `[[arguments], "standard input", [{"name": "in.txt", "content": ".."}]]` and answers
`{"stdout": "..", "exit": 0, "files": [every file left in its folder]}`.
An input that can never come: limit it under `"domain"` in `blood-anything.json`, such as `{"people": {"max": 1000}}`.

For a new feature start again at 1: add its examples, `lock`, then write it.
