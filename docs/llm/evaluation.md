# Do these pages work? A test with fresh agents

Answers: how well agents port and write new things with these pages alone, what it costs, and where Blood's own docs differ from its compiler. 2026-12-22, Blood 0.0.19.

## Setup

Six originals the agents had not seen, in `evaluation/`. Each agent got the repository's docs, one original with its project file, and the compiler. No web, no other
source, no help. Done means `gate` says PASS. Two models: `claude-opus-5-6` at medium effort and `claude-haiku-5-5`. One run per model and port.

| Port | Source | Level | What makes it hard |
|---|---|---|---|
| `mix_c` | C, 20 lines | easy | wrapping 8 and 32 bit arithmetic, signed bytes |
| `histogram_js` | JavaScript, 12 lines | easy | NaN, infinities, `Math.round`, `Math.max` |
| `word_count_go` | Go, 50 lines | medium | Unicode text, maps, sorting |
| `trade_lua` | LuaJIT, 40 lines | medium | optional fields, numbers in text, early exit |
| `calc_py` | Python, 150 lines | hard | tokenizer, two stacks, many error texts, `repr`, `round` |
| `tariff_ts` | TypeScript, 85 lines | hard | records, a regular expression, UTF-16 order, `toFixed` |

## Results

| Port | Opus | Haiku |
|---|---|---|
| `mix_c` | PASS, 3 builds, 0 compiler errors | PASS, 1 build, 0 |
| `histogram_js` | PASS, 2 builds, 1 (`type_mismatch`: returned `[T]`, not `Vec<T>`) | PASS, 1 build, 0 |
| `word_count_go` | PASS, 2 builds, 0 (a compiler cache in `port/` stopped one) | PASS, 1 build, 0 |
| `trade_lua` | PASS, 1 build, 0 | PASS, 2 builds, 0 (first gate too slow) |
| `calc_py` | PASS, 1 build, 0 (first gate: `literals`) | PASS, 2 builds, 0 (first gate: `literals`) |
| `tariff_ts` | PASS, 1 build, 0 | PASS, 2 builds, 1 (`view_escapes`: a missing `.clone()`) |

**Opus 6 of 6, Haiku 6 of 6.** No port ever gave a wrong answer in `diff`.

Afterwards every port was put into a clean project with the untouched original: 2,000 to 4,816 newly recorded inputs and 20,000 fresh ones each, no difference.

**What to know about these numbers:**

- The speed bar of `mix_c` was lowered from 0.3 to 0.1 during the test. The tool passed byte lists one byte at a time, and C is fast: no port could reach it.
- Five of the six originals are compiled or run in a JIT. Against those the ports ran at 0.2x to 1.3x, packing included. Against Python 6x and 8.6x.
- The pages were improved between runs, so not every agent read the same text.
- **PASS is not proof.** Both of Haiku's `word_count_go` ports treat `Ⅳ` and U+0345 as letters, and Go does not. No generated input held them then, so both passed. The page had named the risk. Opus printed Go's letter table and ported that. The tool now puts both characters into generated text. Checked again with it: both Haiku ports fail, with 50 wrong answers within the first 98 recorded inputs, and Opus's port passes all 508 recorded and 5,000 fresh ones. Characters like these that nobody has thought of yet can still slip through.
- One run each: a repeat may differ.

## Something new, with the skill `blood` alone

Five fresh agents, Opus 5.6 and Haiku 5.5 at medium effort, got the skill, the native compiler on Windows and one task that is not a port. They could open the pages the skill names. No other help. One run each.

| Task | Model | Result | Runs of `blood check` | Compiler errors |
|---|---|---|---|---|
| log counter: file, arguments | Opus | works | 4 | 1 (`u128` does not exist) |
| moving median, called from Python | Haiku | works | 1 | 0 |
| `examples/csvstat`: options, standard input, JSON | Haiku | works | 4 | 4, all a missing `?` |
| `examples/closest`: for Python and Node.js | Opus | works | 6 | 2 (`type_mismatch`, `service_wiring`) |
| `examples/linkcheck`: folders, network, threads | Opus | works | 6 | 4 (2 `type_mismatch`, `service_wiring`, `view_escapes`) |

- "Works" was checked again without the agent for four of them: 500 random lists for the median, 120 random files for `csvstat`, 4,000 cases for `closest` with the agent's own comparison, and 33 links broken on
  purpose for `linkcheck`. No difference. The log counter was only reported by its agent.
- The skill was corrected after the first two runs, and the pages after all five. The gaps they named are in [new.md](new.md) now.
- On Linux the three examples were run afterwards: `csvstat` and `closest` as they were. `linkcheck` needed two corrections, a lock file that Windows and Linux can't share and its own cache folder that it checked too.
- **Not tested:** any program that runs for long, a server.

## The text to paste, and nothing else

Three more fresh agents got only the README's text for something new, with a folder and one sentence filled in. Nobody told them that it was a test or asked them to report trouble: what held them up was read from their
activity afterwards.

| Task | Model | Result | Checked again without the agent | Compiler errors |
|---|---|---|---|---|
| repeated lines in several files | Haiku | works | 150 random runs, no difference | 0, compiled at the first `check` |
| time ranges merged, called from Python | Opus | works | 3,000 random lists, no difference | 0 |
| longest line of each file, **after the fixes below** | Opus | works | 120 random runs, no difference | 2 (`type_mismatch`, `view_escapes` twice in a row) |

What held them up, and what changed:

- **Clang on Windows:** the skill did not say where it usually is. The second agent searched whole disks for about four minutes. The skill now names the folders, and the third agent found it at the first look.
- **Broken text in one of several files:** the message could not name the file. [new.md](new.md) now shows how. The third agent solved it its own way.
- **Views:** `.clone()` of a `view str` is still a view, and a list of views over a part of a text cannot be kept. Both are in [errors.md](errors.md) now. This last change was not tested with another agent.
- **Examples first:** the two Opus runs wrote them down before the code, and one saw 8 of 9 fail against empty code. Haiku wrote examples and code in one step, and corrected a wrong expected answer after it saw the
  program's. The text cannot enforce the order.

Limits: one run per task, on one Windows PC where the compiler was already built. Haiku also loaded a copy of the skill that was installed there and names the compiler's place. The pages came from a local server,
because they were not public yet; only the address in the text differed. Nothing here ran on Linux.

## The text to paste, with the gate as the finish line

The text in the README now ends with `gate` says PASS. Two more fresh agents got it, with a folder and one sentence filled in, and nothing else. One run each.

| Task | Model | Result | Checked again without the agent | Examples failing before the code | Planted mistakes caught |
|---|---|---|---|---|---|
| rooms needed for a list of meetings, called from Python | Haiku | PASS | 3,000 random lists, no difference | 9 of 11 | 23 of 23 |
| fill a text template from a file of values | Opus | PASS | 1,500 random runs, no difference | 23 of 27 | 39 of 39 |

What held them up, and what changed:

- **Records:** the pages did not say how to declare one for new code. Haiku found it in the tool's source. [new.md](new.md) shows it now.
- **Rules that call the code:** Haiku tried, and the compiler refused. The page says now that they can't.
- **The types in a program's rules:** Opus looked them up in the source. They are in the page now.
- **Names guessed from Rust:** `contains_key` and `to_lower` cost Opus one failed check. Both are in the page now.
- **What the gate found:** Opus's first gate failed on two places that no example reached. One got an example. The other, a message for a file that is not text, can't have one: Opus wrote down why and tested it by hand.
- **What the gate did not find:** on Windows, Opus's program overwrites its own template when the result has the same name in other capitals. Its report said so itself. The page warns of it now.

Limits: one run per task, on one Windows PC where the compiler was already built and where Haiku also read notes about it. Both installed from a local copy, because this version was not public yet. The changes above
were not tested with another agent. After these two runs the gate became stricter: it plants more kinds of mistakes and asks for every arm of `match` and `catch`. The two projects were not checked with it again.

## Less text, same result

After the first twelve runs the pages were split, so that a port needs about 13,000 tokens of reading in place of 29,000. Six fresh agents repeated the four harder ports.

| | Longer pages | Shorter pages |
|---|---|---|
| PASS | 6 of 6 | 6 of 6 |
| Passed at the first gate | 3 of 6 | 6 of 6 |
| Runs with a compiler error | 1 | 1 |
| Model calls | 74 | 61 |
| Tokens written into the context | 688,000 | 596,000 |
| Tokens read again from the cache | 8.8 million | 6.2 million |
| Tokens produced | 161,000 | 145,000 |

The shorter pages stayed. Part of the gain at the first gate comes from other fixes made in between: a faster float recipe, and `literals` no longer counting test files.

## Tokens per run until PASS

Read from the session logs. The numbers include the agent program's own instructions, the same for all runs. `cached` is the context sent again with every call.

| Run | Calls | New input | Cached | Output |
|---|---|---|---|---|
| mix_c, Opus | 9 | 73,661 | 761,175 | 5,167 |
| word_count_go, Opus | 10 | 88,689 | 966,586 | 6,493 |
| histogram_js, Opus | 6 | 67,973 | 447,265 | 3,450 |
| trade_lua, Opus | 6 | 95,030 | 571,509 | 5,343 |
| calc_py, Opus | 8 | 99,623 | 779,665 | 10,364 |
| tariff_ts, Opus | 5 | 92,934 | 395,149 | 8,763 |
| mix_c, Haiku | 17 | 95,901 | 1,760,548 | 12,760 |
| word_count_go, Haiku | 15 | 91,185 | 1,577,499 | 14,706 |
| histogram_js, Haiku | 12 | 88,249 | 1,129,602 | 14,745 |
| trade_lua, Haiku | 11 | 93,381 | 1,058,912 | 24,770 |
| calc_py, Haiku | 22 | 137,906 | 2,895,640 | 57,018 |
| tariff_ts, Haiku | 13 | 173,144 | 2,098,739 | 45,508 |
| calc_py, Opus, shorter pages | 8 | 92,903 | 736,886 | 9,469 |
| tariff_ts, Opus, shorter pages | 5 | 79,196 | 374,474 | 5,568 |
| word_count_go, Haiku, shorter pages | 10 | 85,016 | 938,481 | 15,203 |
| trade_lua, Haiku, shorter pages | 11 | 90,007 | 1,051,421 | 19,129 |
| calc_py, Haiku, shorter pages | 16 | 137,195 | 1,943,940 | 57,551 |
| tariff_ts, Haiku, shorter pages | 11 | 111,375 | 1,144,226 | 37,937 |

## What the agents' reports changed

`[T]` in a signature is `Vec<T>` in Blood; LuaJIT's `%`, `max` and `min`, which were wrong here; JavaScript's `trim` and text order; character escapes; the settings table;
reserved names; `try` with one or several error types; where to run `blood map`; a hint that `view_escapes` is fixed at the line marked `borrowed here`.

## What stays hard

- Exact Unicode categories, and `upper`/`lower` where one letter becomes two: std has no function for them.
- The last bits of `sin`, `exp`, `ln`, `pow` against other libraries: not tested here.
- Beating a compiled original on lists and text through the packed bridge. Use your own export ([embedding.md](embedding.md)).
- Originals that recurse deeply, that need more than one function to be ported together, or that are not pure: not tested here.

## Where Blood's own docs differ from its compiler

Measured with 0.0.19; these pages follow the compiler.

| Blood's docs say | The compiler does |
|---|---|
| leading-dot patterns such as `.Empty` work in `catch` | an enum error needs its type there: `Fault.Empty`, else `unsupported_pattern` |
| a `fail` the signature does not name is `undeclared_failure` | `unhandled_failure` |
| a stored closure is `second_class_closure` | `unsupported closure`, without a code |
| an `as` cast is `old_syntax` | `syntax_error` |
| changing `xs` inside `for x in mut xs` is `aliased_loop_source` | `live_view` |
| a struct that holds `Option` of itself is refused | `blood check` accepts the definition; not tested further |
