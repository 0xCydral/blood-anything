# split_bill

New code in Blood, checked by `blood-anything`. `blood-anything next` always says the one thing to do now.

1. Write `examples.jsonl` first: at least five lines `{"args": [..], "ok": .., "why": "how you know"}`. Work the answers out by hand, never by running the code.
2. `blood-anything lock`. The code is still empty, so the examples must fail now.
3. Write the code in `src/split_bill.blood`, then `blood-anything build` and `blood-anything diff`.
4. Write `rules.blood`: `pub fn rule_..(the arguments, answer) -> bool`, for what must hold for every input. `blood-anything fuzz` tries them.
5. `blood-anything gate`. Only its PASS counts.

The code may only calculate; a program may also use `std.sys.Fs`, `std.sys.Stdio` and `std.sys.Env`, named one by one in `needs`, not `std.sys.Host`.
A program gets `[[arguments], "standard input", [{"name": "in.txt", "content": ".."}]]` and answers
`{"stdout": "..", "exit": 0, "files": [every file left in its folder]}`.

For a new feature start again at 1: add its examples, `lock`, then write it. `blood-anything guide blood` teaches the language.
