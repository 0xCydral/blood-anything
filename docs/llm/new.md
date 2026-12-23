# Something new in Blood: from an idea to a tested program

Answers: how to plan, write and test a new program or library in Blood. Blood 0.0.19. Start with the skill [`blood`](../../skills/blood/SKILL.md);
this page is the next step. The language: [blood.md](blood.md). Calling a library from other languages: [embedding.md](embedding.md).

## Is Blood the right choice?

| Good for | Not for |
|---|---|
| a fast pure core that another program calls | anything that must be stable for years: Blood is an early pre-alpha |
| a command-line tool that reads, computes and prints | cryptography or TLS you depend on: its makers call theirs unaudited |
| work where every right (files, network, clock) must be visible | macOS and ARM with these pages: nothing here was tested there |

## The order that works

1. **Write down what it does**, with five or more examples of input and right answer, worked out by hand and not by the program. Include empty, huge, broken and missing input.
2. **Choose the border.** Program: arguments, standard input, exit codes. Library: numbers and flat structs, a status, `mut out: [T]`.
3. **Split pure from impure.** The pure part has no `needs` and takes text or lists. It holds nearly all code and nearly all tests. Thin functions around it read, write and print.
4. **Pure part first**, one function and one test at a time, with `blood check` after each. The examples of step 1 become tests.
5. **Then the thin part**, tested in memory (below), and last `main`, which turns every failure into a message and an exit code.
6. `blood lint`, `blood test --release`, `blood build`, and run the real program on real input, also with wrong usage and a missing file.

Two examples pass the gate below: `examples/split_bill` and `examples/csv_sum`. Three larger ones are plain Blood without it, each written by an agent that had only the skill: `examples/csvstat` (arguments, files, standard input, JSON), `examples/closest`
(library for Python and Node.js) and `examples/linkcheck` (folders, files, network, threads).

## Checked by `blood-anything`: the way to a PASS

Use it when the code is one function that only calculates, or a program that uses arguments, standard input and output, and files. It has no network, no clock, starts no other program, and does not check speed.
For anything else, follow the order above with `blood check` and `blood test`.

```sh
blood-anything new NAME --kind library '(total: u64, people: u32) -> [u64]'      # or: new NAME --kind program
blood-anything -C NAME next                                                       # always names the one next step
```

1. **`examples.jsonl`**, one JSON object per line, five or more different inputs: `{"args": [1000, 3], "ok": [334, 333, 333], "why": "3 x 333 = 999, one cent is left for the first"}`. `why` says how you know.
2. **`rules.blood`**: what must hold for **every** input, not a second copy of the code. Rules can't call your code: they see only the input and `answer`.

```blood
namespace rules

pub fn rule_nothing_lost(total: u64, people: u32, answer: [u64]) -> bool {
    let sum: u64 = 0
    for share in answer { sum += share }
    people == 0 || sum == total
}
```

**Records:** declare each one with `--record`, and `new` writes the `struct` into `src`. In an example a record is an object, in a rule its type is `NAME.Line`:

```sh
blood-anything new basket --kind library '(lines: [Line]) -> u64' --record 'Line=sku: str, cents: u64'
```

```json
{"args": [[{"sku": "tea", "cents": 250}, {"sku": "cup", "cents": 400}]], "ok": 650, "why": "250 + 400"}
```

`pub fn rule_X(lines: [basket.Line], answer: u64) -> bool`

3. **`lock`** before the code. At least five examples must fail against the empty code. An example with the answer of the empty code (`[]`, `0`) passes at once and does not count.
4. **The code** in `src/NAME.blood`. A list in the signature is `[T]`, and the function returns `Vec<T>`. Then `build`, `diff` (the examples) and `fuzz` (fresh inputs and rules).
5. **`gate`**. A later feature: add its examples, `lock`, see them fail, write it.

**A program** gets `[[arguments], "standard input", [files]]`, runs in a folder with only these files, and answers with everything it leaves there. What it prints to standard error is not compared:

```json
{"args": [["a.csv", "2"], "", [{"name": "a.csv", "content": "x,10\ny,-4\n"}]], "ok": {"stdout": "6\n", "exit": 0, "files": [{"name": "a.csv", "content": "x,10\ny,-4\n"}]}, "why": "10 - 4 = 6"}
```

Its rules have the form `pub fn rule_X(args: [str], stdin: str, files: [program.File], answer: program.Outcome) -> bool`, where `program.File` is `{ name: str, content: str }` and
`program.Outcome` is `{ stdout: str, exit: i32, files: Vec<File> }`. A file in an example is always text, so test broken bytes with a Blood test in memory (below).

**A program that writes a file:** compare its name with the input files first. On Windows `A.txt` and `a.txt` are the same file, and `std.path.normalize` does not know that: compare both with `std.text.lower` too.

**Names that are not Rust's:** `m.contains(k)` for a map, not `contains_key`; `std.text.lower(s)`, not `to_lower`. All of them: [std.md](std.md).

| `gate` says | It means | Do |
|---|---|---|
| `fresh`: no answer within 10 s, or a trap | an input you did not think of | handle it. If it can never come, limit it: `"domain": {"people": {"max": 1000}}` in `blood-anything.json` |
| `strength`: a planted mistake was not caught, with an input | no example or rule notices when this line is wrong | work out the right answer for that input **by hand** and add it as an example, then `lock` |
| `strength`: no input reaches a place | code that nothing tries: a function, branch, loop, closure, or arm of `match` and `catch` | add an example that gets there, or a Blood test with a service that fails. If neither is possible: `{"at": "src/NAME.blood:38", "why": "only when the disk is full"}` in `accepted.jsonl`. **Never delete error handling for a PASS** |
| `rules`: no planted mistake ever breaks a rule | the rule may say too little | only a hint, unless it is so for every rule |
| `examples`: only N failed when they were locked | they came after the code | write examples for what is still missing first |
| `sources` | an `@export`, another service, or a changed `package.blood` | take it out; to call the code from outside see below |

**Calling a checked library:** `build` leaves `.work/libbridge.so` or `.work\bridge.dll` with one function, `ba_call`. [embedding.md](embedding.md) has a Python caller for it. For an `@export` of your own make a second package
with a copy of `src` and one more file for the export; `gate` does not cover that file, so compare its answers with the examples yourself.

A PASS says that the code does what the examples and rules say, and that they would notice a mistake. It can't say that they are what the person wanted: show them.

## Rights: `needs`, `provide`, `caps`

- A function that touches the world says so: `needs { std.sys.Fs }`. So does every function that calls it. Without it: `service_wiring`.
- `main` names what it uses: `needs { std.sys.Env, std.sys.Fs, std.sys.Stdio }` for arguments, files and printing. `std.sys.Host` is all services at once; a program under `gate` can't use it. A test says `provide { .. } { .. }` and chooses real or pretended ones.
- `caps` in `package.blood` is the upper limit for the whole package: `caps: []` for a library that must not touch anything, `caps: [.Fs, .Stdio, .Env]` for a file tool. Leave it out and the package may use what its `needs` add up to.

| Service | For | Examples |
|---|---|---|
| `std.sys.Fs` | files | `read_text(path)`, `read(path)`, `write_atomic(path, bytes)`, `exists(path)`, `list(path)`, `make_dir_all(path)` |
| `std.sys.Stdio` | input and output | `write_out(text)`, `eprintln(text)`, `read_all_bytes(limit)` |
| `std.sys.Env` | arguments, variables | `std.os.args()`, `std.sys.Env.var("HOME")` |
| `std.sys.Clock` | time | `std.sys.Clock.now()`, in nanoseconds |

Text fits wherever a signature says `[u8]`, so `write_out("$n\n")?` is right. `blood map --sig` does not list the members of a service: `blood show --docs std.sys.Fs` does. `blood guide effects` explains the rules.

## A program that is tested without disk or screen

```blood
namespace report

@derive(std.Json)
struct Config { title: str, limit: u64, note: Option<str> }

/// The pure part: no rights, all the logic.
fn report(c: Config, text: str) -> str {
    let long: u64 = 0
    for line in text.lines() { if line.char_count() > c.limit { long += 1 } }
    "${c.title}: $long lines are too long\n"
}

/// The thin part: reads, calls the pure part, prints.
fn run(config: str) needs { std.sys.Fs, std.sys.Stdio } fails { std.sys.IoError, std.Malformed, std.json.Bad } {
    let c = std.json.decode<Config>(std.sys.Fs.read_text(config)?)?
    let text = std.sys.Stdio.read_all_bytes(100_000_000)?.into_str()?
    std.sys.Stdio.write_out(report(c, text))?
}

pub fn main() -> u8 needs { std.sys.Env, std.sys.Fs, std.sys.Stdio } {
    let args = std.os.args()
    if args.len() != 1 {
        std.sys.Stdio.eprintln("usage: report CONFIG < TEXT")
        return 2
    }
    try {
        run(args[0])?
        0
    } catch {
        std.sys.IoError { kind, path } => { std.sys.Stdio.eprintln("$path: ${kind.message()}"); 1 }
        std.Malformed { .. } => { std.sys.Stdio.eprintln("not UTF-8 text"); 1 }
        std.json.Bad { at, .. } => { std.sys.Stdio.eprintln("${args[0]}: bad JSON at byte $at"); 1 }
    }
}

test "the whole program, in memory" {
    provide { std.sys.MemFs, std.sys.Stdio.Capture } {
        std.sys.Fs.write_atomic("/c.json", "{\"title\": \"T\", \"limit\": 3}")?
        std.sys.Stdio.Capture.feed_text("abc\nabcd\n")
        run("/c.json")?
        assert std.sys.Stdio.Capture.stdout_text()? == "T: 1 lines are too long\n"
    }
}

test "a missing file is a failure, not an empty answer" {
    provide { std.sys.MemFs, std.sys.Stdio.Capture } {
        let seen = try { run("/no.json")?; "nothing" } catch { std.sys.IoError { path, .. } => path.clone(), _ => "other" }
        assert seen == "/no.json"
    }
}
```

## Folders

```blood
fn text_files(root: str) -> Vec<str> needs { std.sys.Fs } fails { std.sys.IoError } {
    let found: Vec<str> = []
    let folders: Vec<str> = [root.clone()]             // a list instead of recursion
    while folders.try_pop() is .Some(folder) {
        for entry in std.sys.Fs.list(folder)? {
            let path = std.path.join(folder, entry.name)
            match entry.kind {
                .Dir => folders.push(path)
                .File if path.ends_with(".txt") => found.push(path)
                _ => {}                                // symbolic links are not followed
            }
        }
    }
    found.sort()
    found
}

test "folders in memory" {
    provide { std.sys.MemFs } {
        std.sys.Fs.make_dir_all("/w/sub")?
        std.sys.write_text("/w/sub/a.txt", "x")?
        std.sys.write_text("/w/b.md", "x")?
        assert text_files("/w")? == ["/w/sub/a.txt"]
    }
}
```

`std.path.normalize("a/../b")` cleans a path. For a file that may hold broken text: `std.text.from_utf8_lossy(std.sys.Fs.read(path)?)`.

## Threads

`std.tasks.par_map(list, { q => .. })` runs a function on all items at once, in a function that `needs { std.tasks.Tasks }`. `std.sys.Host` does not hold it: **`main` or a test must write
`provide { std.tasks.PoolTasks } { .. }`**, and a helper cannot (`service_wiring`). Example: [more.md](more.md). `blood guide concurrency` has channels and locks.

## Network

The standard library has sockets (`std.sys.Net`) and no HTTP. HTTP and HTTPS come with Blood's own package `http`, tried here as a client on Windows:

1. `blood pkg add http` stops and prints the rights it wants. Copy its `Dep` and `Grant` lines into `package.blood`. If your package has `caps`, they must include those of `http` too. Then `blood pkg lock`. Its `package.lock` works on the system that made it: the checksum of `http` differs between Windows and Linux (`package hash mismatch`), so make it again there.
2. `main` provides the client, and the functions in between say `needs { http.Client }`:

```blood skip=needs the package http, examples/linkcheck compiles it
provide { std.tasks.PoolTasks, http.DnsLookup, http.Client.Reactor(http.ClientReactorConfig {}) } {
    let answers = http.Client.execute_all(requests, 8)        // `requests` is a Vec<http.ClientRequest>, 8 at a time
}
```

3. A request: `http.ClientRequest.get(address).with_timeout(limit).with_max_response_bytes(65_536)`. The time limit counts from the start of the whole list, so send long lists in batches.
4. Test without a network: `provide { http.Client.Stub(http.ClientStubConfig.empty()) } { http.ClientStubCtrl.on_get("/x", 200, "hello") .. }`.

`http://` and private addresses are refused unless the configuration has `allow_http: true` and `allow_private_ips: true`. **Its TLS is unaudited, TLS 1.3 only and IPv4 only:** fine for reading public
pages, not for secrets. `examples/linkcheck/web.blood` is complete. A server was not tried here.

## JSON

`@derive(std.Json)` on a struct gives `std.json.encode(value)` and `std.json.decode<T>(text)`. An `Option` field may be missing or `null`; any other missing field fails with `std.json.Bad`, which holds the
place (`at`), the `field` and what was `expected`. `blood map --sig 'std.json.*'` lists the rest.

## Failures

- One `enum` per part of the program (`CsvError.Row { line, cells, want }`), with what the message needs. Text is written in `main`, not where it fails.
- `fails` lists everything that can happen: `read_text` fails with `std.sys.IoError`, which holds the path, and with `std.Malformed` (not UTF-8), which does not. With more than one file, turn it into your own failure where the path is known:

```blood
struct NotText { path: str }

fn read(path: str) -> str needs { std.sys.Fs } fails { std.sys.IoError, NotText } {
    std.sys.Fs.read_text(path) catch {
        std.Malformed { .. } => fail NotText { path: path.clone() }
        _ => ?                                          // every other failure passes on
    }
}

test "the message can name the file" {
    provide { std.sys.MemFs } {
        std.sys.Fs.write_atomic("/x", [0xff])?
        let seen = try { read("/x")? } catch { NotText { path } => path.clone(), _ => "other" }
        assert seen == "/x"
    }
}
```

- `try f()` makes a `Result` only when `f` has exactly one failure type. With more: `try { f()?; .. } catch { .. }`.
- `main` that lets a failure out prints `blood failure:` and ends with exit code 1. A trap ends with 101.
- A `catch` that swallows everything (`_ => 0`) hides the next mistake. Name the failure; `blood lint` complains otherwise.

## What agents ran into

| What happened | Do |
|---|---|
| `std.sys.Fs.read_text(path)` without `?` | every call that can fail needs `?`, `??` or `catch`, also as the last line of a function |
| `u128` does not exist | `u64` with `checked_add(n)?`, which fails with `std.Overflow` |
| `parse_u64("+7")` is 7, and `parse_f64` reads `nan` and `inf` | check first when your format forbids it: `x.is_finite()` |
| a character from `s.chars()` does not fit a `Vec<u32>` | `let q: u32 = c`, then push `q` |
| `f([g(a) for a in list])` gives `type_mismatch` | a list built from a list needs a name first: `let q = [g(a) for a in list]; f(q)` |
| `if m.get_view(k) is .Some(q)`, and then `q` is stored | `view_escapes`: use `m.get_cloned(k)` |
| printing `ñ` on Windows looks wrong when redirected from Python | the Blood program writes UTF-8; set the reader to UTF-8 |
