<div align="center">

<h1><picture>
  <source media="(prefers-reduced-motion: reduce) and (max-width: 600px)" srcset="docs/assets/banner-mobile.png">
  <source media="(prefers-reduced-motion: reduce)" srcset="docs/assets/banner.png">
  <source media="(max-width: 600px)" srcset="docs/assets/banner-mobile.gif">
  <img src="docs/assets/banner.gif" alt="blood-anything: write anything new, port anything old, checked either way. Blood runs down from four boxes, an idea and code in Python, Go and Lua, past a check mark into four boxes named .blood." width="1600" style="width:100%;max-width:1600px;height:auto">
</picture></h1>

**Let a coding agent write something new in the Blood language, or move one slow function to it, and have the result checked against known answers and fresh inputs.**

<a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-dc1f3a?style=for-the-badge&labelColor=0a0a0a" alt="License MIT"></a>
<a href="https://github.com/0xCydral/blood-anything/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/0xCydral/blood-anything/ci.yml?branch=main&style=for-the-badge&label=CI&labelColor=0a0a0a&color=dc1f3a" alt="State of the checks on main"></a>
<img src="https://img.shields.io/badge/Rust-1.88%2B-dc1f3a?style=for-the-badge&labelColor=0a0a0a&logo=rust&logoColor=white" alt="Rust 1.88 or newer">
<img src="https://img.shields.io/badge/Blood-0.0.19-dc1f3a?style=for-the-badge&labelColor=0a0a0a" alt="Works with Blood 0.0.19 only">
<img src="https://img.shields.io/badge/Platform-Linux%20%7C%20Windows-dc1f3a?style=for-the-badge&labelColor=0a0a0a" alt="Platform: Linux and Windows on x86-64, both tested by hand">
<img src="https://img.shields.io/badge/version-0.3.0-dc1f3a?style=for-the-badge&labelColor=0a0a0a" alt="Version 0.3.0">

Not affiliated with the makers of Blood.

</div>

**Users:** [What this is](#what-this-is) · [The idea in 30 seconds](#the-idea-in-30-seconds) · [Paste this into your coding agent](#paste-this-into-your-coding-agent) · [Status](#status) · [How it works](#how-it-works) · [What you need](#what-you-need) · [Install](#install) · [Run it](#run-it) · [Use it from an AI agent](#use-it-from-an-ai-agent) · [Troubleshooting and FAQ](#troubleshooting-and-faq) · [Contributing](#contributing) · [Legal](#legal)

**Developers:** [For developers](#for-developers) · [AGENTS.md](AGENTS.md) for coding agents

## What this is

[Blood](https://github.com/anomalyco/blood) is a young programming language that compiles to fast machine code. It is so new that a coding agent has to learn it first. This repository teaches it, and checks what the agent wrote:

- **Write anything new:** a command-line program, or a library that Python, Node.js or C can call. The agent writes down examples and rules before the code. The tool then runs the examples, tries the rules on fresh inputs, and plants mistakes in the code to see whether anything notices them.
- **Port anything old:** one slow function, from Python, JavaScript, C, Lua, Go or anything else that can read and write lines of text. The original stays. The tool records its answers and compares the new version with them, and on fresh inputs too.

Either way it prints `PASS` only when every check ran and succeeded, and it lists what it did not test. You don't have to know Blood: the pages were tested with agents that had to learn it from them alone.

> [!IMPORTANT]
> Blood is at an early pre-alpha stage, and this tool works with one version of it, 0.0.19. A `PASS` is a careful test, not a proof. See [what a PASS does not prove](#what-a-pass-does-not-prove).

## The idea in 30 seconds

<p align="center"><picture>
  <source media="(prefers-reduced-motion: reduce) and (max-width: 600px)" srcset="docs/assets/explainer-mobile-still.png">
  <source media="(prefers-reduced-motion: reduce)" srcset="docs/assets/explainer-still.png">
  <source media="(max-width: 600px)" srcset="docs/assets/explainer-mobile.gif">
  <img src="docs/assets/explainer.gif" alt="Explainer film without sound. blood-anything teaches your agent Blood, and checks the work. You ask your agent: make it fast, something new or old code to port. First the right answers are written down: by hand for new code, recorded from the original for old code. Blood is a young language, compiled to fast machine code, and your agent never learned it. blood-anything teaches it, and the agent writes the code. The code is checked against the right answers: for the square root of 100 it says 11 instead of 10. That one goes back, is fixed and is checked again. The end is a PASS that lists what was not tested." width="1012" style="width:100%;max-width:1012px;height:auto">
</picture></p>

1. **You say what you want:** something new, or an old function that is too slow.
2. **What is right gets written down first:** examples worked out by hand for new code, the recorded answers of the original for a port.
3. **Your agent writes the Blood code.** This repository teaches it how.
4. **The code is checked** against what was written down. A wrong answer goes back to the agent, with the input that caused it.

## Paste this into your coding agent

**Something new.** Replace the words in capitals:

```text
Write this in the Blood language,
in the folder FOLDER:
WHAT IT SHOULD DO.

Install
github.com/0xCydral/blood-anything
as its README says. Then read
`blood-anything guide skill` and
`blood-anything guide new` completely
before you write any code: Blood is
newer than your training and is not
Rust.

First write down examples and rules,
with answers worked out by hand, and
lock them. Then write the code.
You are done when
`blood-anything -C FOLDER gate`
says PASS.

Then show me the examples and the
rules, a run of the program, and what
the report lists as not tested.
```

**An existing function.** Replace `FUNCTION` and `FILE`:

```text
Port the function FUNCTION in FILE to
Blood with blood-anything, and check
that it answers like the original.

Get
github.com/0xCydral/blood-anything
and run
`cargo install --path . --locked`
in it. Read its AGENTS.md,
docs/llm/blood.md,
docs/llm/porting.md and
docs/llm/from-LANGUAGE.md (the
language of the original) completely
before you write any code: Blood is
newer than your training and is not
Rust.

Work in blood/FUNCTION/ of my project.
Do not change the original or its
recorded answers to make a check pass.
You are done when
`blood-anything -C blood/FUNCTION gate`
says PASS. Then show me the report,
including what it lists as not tested.
```

If you already have a copy of this repository, name its folder instead of the address, and it is installed from there.

## Status

Version 0.3.0. The tool runs end to end on Linux and on Windows, and a [script installs it](#install). Every push is [checked on Linux](https://github.com/0xCydral/blood-anything/actions/workflows/ci.yml): the tests, every code example in the pages, the gate on every example that has one, three more examples, and the self-test. On Windows the push runs the tool's own tests only, and the rest is run by hand. The transcripts are in the repository.

| Area | State |
|---|---|
| Checking a port on Linux | Works on x86-64. All four Python examples pass, and the self-test refuses all 51 cheats it plants, 20 for ports and 31 for new code. [Transcript](docs/linux-proof.txt). |
| Checking a port on Windows | Works on x86-64, with the same examples and self-test. Blood has no Windows release, so you build its compiler once with the scripts here. [Transcript](docs/windows.txt). |
| Checking new code | Works on Linux and Windows, new in 0.3.0. Two examples pass, a library and a program. A library is one function that only calculates. A program may use its arguments, standard input and output, and files, but no network, clock or other programs. [What else it can't do](#known-limits). |
| Teaching agents Blood | Works. Two models ported six functions each, and all 12 ports passed the gate. Two of them still treat one rare letter differently. Ten agents wrote something new. Nine of the results were checked again without the agent, and they work. The tenth was only reported by its agent. Two of the nine have a PASS from the gate. [Method and limits](docs/llm/evaluation.md). |
| Speed | Depends on the original. Of the four Python examples in this repository, three became 3, 4 and 24 times faster. The fourth, mostly text and records, did not gain. Code that is already compiled often does not gain. |
| Blood itself | Early pre-alpha. Another version of Blood needs a new version of this tool. |
| Other systems | macOS and ARM are not tested. |

## How it works

<p align="center"><picture>
  <source media="(max-width: 600px)" srcset="docs/how-it-works-mobile.svg">
  <img src="docs/how-it-works.svg" alt="Flow diagram with two ways in. New: from the idea to examples and rules, written before the code. Old: from the original to a locked recording of its answers. Both lead to code in Blood, written by your agent. The check uses the real compiler, known answers and fresh inputs. The result is PASS with a list of what is not tested, or a wrong answer goes back with the input that caused it." width="880">
</picture></p>

1. **Say what is right, before the code.** For something new, the agent writes at least five examples with answers worked out by hand, and rules that must hold for every input. For a port, the tool asks the original many questions: edge cases, random inputs and your own.
2. **Lock it.** A later change is noticed. For new code the tool also runs the examples against the still empty code, and at least five must fail. An answer copied from finished code would prove nothing.
3. **Write.** Your agent writes the code in Blood.
4. **Build and compare.** The real compiler checks the types, runs the tests and builds. Without a compiler the tool stops. The code then answers the known inputs and fresh ones: at least 2,000 for a port or a library, or every input that its limits allow, and 300 for a program. A wrong answer is shown with the input that caused it.
5. **Decide.** `gate` repeats all of this from a clean build and looks for ways to cheat, such as a copied answer table. For a port it also measures the speed. For new code it plants mistakes, one at a time: up to 100 in a library, up to 60 in a program. In a program, each of them meets the examples and up to 100 of the fresh inputs. When one changes an answer and no example or rule notices, it shows that input and asks for its right answer. Then it says `PASS` or what is wrong.

For example, [`examples/basket`](examples/basket) prices a shopping basket, and Python writes 0.625 there as 0.62. Change line 60 of [its port](examples/basket/port/src/port.blood) from `fmt_f64_fixed_ties_even` to `fmt_f64_fixed`, and it writes 0.63. The port still builds and passes its own test, but the comparison fails with 497 of 509 answers right and shows the inputs that expose the mistake.

## What you need

| | |
|---|---|
| **OS** | Linux or Windows 11, on an x86-64 processor with AVX2 and BMI2. |
| **Rust** | 1.88 or newer, only when there is no release for this version or you build from a checkout. |
| **Blood** | Version 0.0.19. On Linux the [install script](#install) fetches it. On Windows you [build the compiler once](docs/llm/windows.md), which needs a Linux machine for about 5 minutes. |
| **Clang** | 16 or newer. Blood uses it to link. |
| **On Windows** | Also the Visual Studio 2022 C++ Build Tools with a Windows SDK. |
| **The original** | Whatever runs it. The examples need Python 3. |

## Install

Download the script, read it, run it. On Linux:

```sh
curl -fsSLO https://raw.githubusercontent.com/0xCydral/blood-anything/main/install.sh
less install.sh
sh install.sh
```

On Windows, in PowerShell:

```powershell
Invoke-WebRequest -UseBasicParsing -OutFile install.ps1 https://raw.githubusercontent.com/0xCydral/blood-anything/main/install.ps1
notepad install.ps1
powershell -ExecutionPolicy RemoteSigned -File install.ps1
```

- **What it installs:** `blood-anything`, and on Linux also Blood 0.0.19, 120 MB, checked against its SHA-256. A Blood 0.0.19 that is already there is used and left alone. Windows has no Blood release, so there the script says [how to get a compiler](docs/llm/windows.md).
- **The tool itself** comes from the [release](https://github.com/0xCydral/blood-anything/releases), also checked. While there is none for this version, the script builds it from the source, which needs Rust.
- **Clang:** the script says when it is missing and which command installs it. It doesn't run that command.
- **What it leaves alone:** it needs no root or administrator, and doesn't change `PATH` or other settings. It prints the lines that do.

Afterwards, check that everything is there:

```sh
blood-anything doctor
```

<details>
<summary><b>Remove it again</b></summary>

The script leaves a copy of itself beside the tool, and prints the command at the end. On Linux:

```sh
sh ~/.local/share/blood-anything/install.sh uninstall
```

On Windows:

```powershell
powershell -ExecutionPolicy RemoteSigned -File "$env:LOCALAPPDATA\Programs\blood-anything\install.ps1" uninstall
```

The copy always means the folder it is in. It deletes only the files that the script put there, and on Linux its links in `~/.local/bin`. If something else is in the folder, that stays, and the script names it. The Blood compiler keeps caches of its own, on Linux in `~/.cache/blood` and `~/.local/state/blood`. They stay, because another Blood may use them. If you have none, you can delete them.

</details>

<details>
<summary><b>From a source checkout, or in one line on Linux</b></summary>

```sh
git clone https://github.com/0xCydral/blood-anything
cd blood-anything
cargo install --path . --locked
```

Set `BLOOD` to the path of the `blood` program if it is not on your `PATH`, and `BLOOD_CC` to Clang.

If you trust this repository, Linux also takes the script without a file:

```sh
curl -fsSL https://raw.githubusercontent.com/0xCydral/blood-anything/main/install.sh | sh
```

</details>

## Run it

**Try an example first.** `examples/isqrt` replaces a Python function that computes whole square roots. The examples are in the repository, not in the installed packages:

```sh
git clone https://github.com/0xCydral/blood-anything
cd blood-anything

# Every check, from a clean build. The only command that says PASS.
blood-anything -C examples/isqrt gate

# Where a project stands, and the one thing to do next.
blood-anything -C examples/isqrt next
```

**Port a function of your own:**

```sh
# 1. Make a project: the function's name, what goes in, what comes out.
blood-anything -C myport init area '(w: f64, h: f64) -> f64'

# 2. Connect your original (see "Your own function" below), then record its answers.
blood-anything -C myport record

# 3. Write myport/port/src/port.blood and a test. Repeat until both are fine.
blood-anything -C myport build
blood-anything -C myport diff

# 4. Try fresh inputs, then ask for the verdict.
blood-anything -C myport fuzz --count 20000
blood-anything -C myport gate
```

**Write something new.** [`examples/split_bill`](examples/split_bill) is this library, finished:

```sh
# 1. Make a project. It builds at once and does nothing yet. For a command-line program: --kind program, and no signature.
blood-anything new split --kind library '(total: u64, people: u32) -> [u64]'

# 2. Write split/examples.jsonl and split/rules.blood, with answers worked out by hand. Then lock the examples.
blood-anything -C split lock

# 3. Write split/src/split.blood. Repeat until all are fine: the build, the examples, the rules on fresh inputs.
blood-anything -C split build
blood-anything -C split diff
blood-anything -C split fuzz

# 4. Ask for the verdict.
blood-anything -C split gate
```

| Command | What it does |
|---|---|
| `next` | Says where the project stands and names the next command. |
| `guide [PAGE]` | Prints the pages that teach an agent this tool and Blood. |
| `doctor` | Looks for the compiler, Clang and the original. |
| `new NAME --kind KIND` | Writes a project in the folder `NAME`: a new `program` or `library`, or a `port`. |
| `lock` | Locks the examples of new code, and notes which of them the code fails now. |
| `init NAME SIGNATURE` | Writes a project for a port into the folder that `-C` names. |
| `record` | Asks the original of a port for answers and locks them. |
| `build` | Checks, tests and builds the code. For a port, `--windows DIR` also makes objects for a Windows PC. |
| `diff` | Compares the code with the recording, or with the examples. |
| `fuzz` | Checks on fresh inputs: against the original, or with the rules. `--count N`, and `--seed N` to repeat a run. |
| `bench` | Times the original and the port. |
| `gate` | Runs every check. Only this says `PASS`. |
| `selftest` | Checks the tool itself: 6 honest projects must pass and 51 planted cheats must be refused. |

Every command takes `--json`. The exit code is 0 when all is fine, 1 when a check failed or could not be made, 2 for wrong usage and 3 when there is no Blood compiler.

## Use it from an AI agent

Agents are the main users of this project. [The two texts above](#paste-this-into-your-coding-agent) are enough to start one. The rest of the way in:

- **[AGENTS.md](AGENTS.md)** has the steps, ten rules that prevent most errors, and which page answers what.
- **[docs/llm/](docs/llm/)** holds the pages: the language, porting from six languages, compiler errors, the standard library, Windows and embedding. Every example in them was checked with the real compiler. [llms-full.txt](llms-full.txt) is all of it in one file.
- **`blood-anything guide`** prints the same pages, so an agent needs only the installed tool.
- **Two skills** for agents that load skills. Copy the folders to your skills folder.
  - [skills/blood/](skills/blood/SKILL.md): write, build, test and debug anything new in Blood, a program or a library. It works without this tool too.
  - [skills/blood-port/](skills/blood-port/SKILL.md): replace one function, and check with this tool that it answers the same.
- **`--json`** gives one object per command, with causes, fixes and the next command. [The fields](docs/llm/output.md).

## Troubleshooting and FAQ

> [!TIP]
> When you are lost, run `blood-anything -C DIR next`. It reads the project and names the one next step.

<details>
<summary><b>Does a <code>PASS</code> mean the new version is correct?</b></summary>

It means the new version gave the same answers as the original on every input that was tried. If the original has a mistake, the new version has it too. The report ends with a list of what was not tested, and [the limits](#what-a-pass-does-not-prove) are written down below.

</details>

<details>
<summary><b>Will my whole program get faster?</b></summary>

Only if the function takes a large part of its time. Measure that first with a profiler. If the program would gain less than 1.3 times even with a function that costs nothing, leave it as it is. The language of the original matters too: in the test with fresh agents, two other Python functions became 6 and 8.6 times faster, and the ports from C, Go, LuaJIT and Node.js ran at 0.2 to 1.3 times the speed of their originals. Most of that cost is packing lists and text for the call. [The measurements](docs/llm/evaluation.md).

</details>

<details>
<summary><b>It stops with exit code 3.</b></summary>

There is no Blood compiler, or it is not version 0.0.19. Run `blood-anything doctor`, and set `BLOOD` to the path of the `blood` program.

</details>

<details>
<summary><b><code>gate</code> fails on <code>speed</code>, but all answers are right.</b></summary>

The port must be 1.3 times faster than the original by default. If you want the port for another reason, change `min_speedup` in `blood-anything.json`. The report shows the bar it used.

</details>

<details>
<summary><b><code>record</code> says the original is not a pure function.</b></summary>

It gave two different answers to the same input. It probably uses the time, random numbers, a file, or a list without a fixed order. Pass such things in as inputs, or leave that part out of the port.

</details>

<details>
<summary><b>Can I use it on Windows?</b></summary>

Yes. Blood 0.0.19 has no Windows release, and there are two ways around that. You can build a native compiler once from parts made on Linux, and then everything runs on Windows. Or you build each port on Linux and check it on Windows with `gate --bundle`. [Both ways, step by step](docs/llm/windows.md).

</details>

<details>
<summary><b>What happens to my program when the port fails while it runs?</b></summary>

After an overflow or a bad index, Blood stops the call and returns 0, which looks like an answer. Your program must read a flag after every call to tell the difference, and then use the original. [The rules for calling a port](#calling-a-port-from-your-program) are short and matter.

</details>

<details>
<summary><b>What leaves my machine?</b></summary>

The tool has no network code. It runs your original and the Blood compiler. It writes into the folders you name, and `selftest` into a temporary folder that it removes. The Blood compiler may leave a folder of empty lock files in the system's temporary folder. On Linux a port or a library is checked in a process that can't open files, use the network or start programs. It could still delete or rename files. A new program, and everything on Windows, runs with your rights. The coding agent you use has its own rules about what it sends.

</details>

<details>
<summary><b>Is this the official Blood tool, or the other project with this name?</b></summary>

Neither. It is not affiliated with the makers of Blood. It is also not related to [agnogad/blood-anything](https://github.com/agnogad/blood-anything), an earlier project with the same idea and a simulated build, or to the npm and crates.io packages of that name.

</details>

## Contributing

The most useful help is a port that passes although it is wrong, or an honest port that is refused. [Open an issue](https://github.com/0xCydral/blood-anything/issues/new/choose) with the project folder or a small example. Mistakes in the pages for agents are just as welcome: say what the agent wrote, and what the compiler answered.

[CONTRIBUTING.md](CONTRIBUTING.md) says how to change the code and the pages. Something that harms people who run the tool goes through [SECURITY.md](SECURITY.md), not into an issue.

## Legal

blood-anything runs the original you name, the port and the Blood compiler with your rights. Read a project from someone else before you run it. The tool itself sends nothing: see the [privacy policy](PRIVACY.md).

It is licensed under the MIT license. See [LICENSE](LICENSE) and the [third-party notices](THIRD-PARTY-NOTICES.md). Blood is a separate project under its own license, and this project is not affiliated with it.

---

## For developers

Everything below is reference material: connecting an original, the settings, calling a port, the limits, the repository and the tests.

### Your own function

`init` writes `blood-anything.json` and the folder `port/`. Point `"original"` in that file at a program that reads one JSON object per line and answers with one per line:

| It gets | It answers |
|---|---|
| `{"args":[2.0,3.5]}` | `{"ok":7.0}`, or `{"err":"why"}` for an input it refuses |
| `{"bench":[[2.0,3.5],[1.0,1.0]],"reps":100}` | `{"ns":48211}`, its own time for all cases, 100 times |

NaN and the infinities travel as `"NaN"`, `"Infinity"` and `"-Infinity"`. A missing optional value is `null`. Requests are plain ASCII, and answers must be UTF-8. [`examples/basket/original.py`](examples/basket/original.py) is a complete original.

**Types:** `u8` to `u64`, `i8` to `i64`, `f32`, `f64`, `bool`, `str`, lists `[T]`, optional `T?`, and records named in `"records"`. [`examples/all_types`](examples/all_types) uses all kinds. It is there for the types, so its speed bar is low.

### Settings

`blood-anything.json` holds the settings of one project. New code uses `kind`, `name`, `signature`, `records` and `domain`; the rest is for ports:

| Setting | Default | Meaning |
|---|---|---|
| `name`, `signature`, `records` | from `init` | The function's name, its inputs and result, and the records they use. |
| `original` | `python3 original.py` | `command`, `windows_command` when it differs, and `files`, whose content is locked by `record`. |
| `domain` | none | Limits on the inputs, by argument or `argument.field`, see below. |
| `floats` | `"exact"` | The same bits, or `{"relative": 1e-12}` for a tolerance. |
| `cases`, `seed` | `300`, `1` | Inputs to record. Your own go in `inputs.jsonl`, one list of arguments per line. |
| `held_out` | `2000` | Fresh inputs in `gate`. This is also the smallest number it takes. |
| `min_speedup`, `batch` | `1.3`, `256` | The speed needed, and the cases per call. |
| `max_refused` | `0` | Recorded inputs the original may refuse. They are not compared. |
| `timeout_seconds` | `10` | Time for one answer. An endless loop fails this way. |
| `recursion_stack_kb` | none | Allows a port that calls itself, and sets the stack it gets: 64 or more. |
| `compiler` | `0.0.19` | Another Blood version, by name. The tool is tested only with the default. |

`domain` says which inputs the real program can send:

| Limit | For | Example |
|---|---|---|
| `min`, `max` | numbers | `"price": {"min": 0, "max": 1000000}` |
| `finite` | floats | `"price": {"finite": true}` leaves out NaN and the infinities |
| `max_len` | text and lists | `"lines": {"max_len": 8}`, and for a field `"lines.sku": {"max_len": 3}` |

Two environment variables: `BLOOD` is the path of the compiler, and `BLOOD_CC` the path of Clang.

### Calling a port from your program

The library that `build` leaves in `.work/` has one function, and `.work/bridge.h` declares it:

```c
uint64_t ba_call(uint64_t count, const uint8_t *input, size_t input_len, uint8_t *out, size_t out_len);
int32_t  blood_cdylib_last_trap(void);
```

- **Read the trap flag after every call, on the same thread.** After an overflow or a bad index the call returns 0, which looks like an answer. Only `blood_cdylib_last_trap()` tells them apart, and the next good call clears it.
- **After a trap, stop using the port.** The heap memory that call owned is lost.
- **On Windows, never unload the DLL.** Once a live thread has used Blood's heap, unloading ends the process (0xC0000005).
- **Running out of stack ends the process** on both systems, and an endless loop never returns. Neither sets a flag. `gate` refuses a port that calls itself, unless you allow it.

[docs/llm/embedding.md](docs/llm/embedding.md) has the byte format, exports of your own with plain numbers, and callers in C, Python and Rust. [`examples/embed`](examples/embed) runs them. The behaviour above was measured on [Linux](docs/linux-probe.txt) and [Windows](docs/windows.txt).

### What a PASS does not prove

- That the port is equal for every input. It is testing, not a proof. Each report lists what it did not test.
- That the original is right. The port copies its mistakes.
- That new code does what you wanted. It does what `examples.jsonl` and `rules.blood` say, and no tool knows whether they say the right thing. Read them.
- That every special input was asked about. A PASS can miss a wrong answer for one kind of input, such as two equal numbers, when no example has it and the rules allow it.
- That there is no cheat of a kind `selftest` does not plant. It plants 51, for example a copied answer table, an edited recording, a rule that always says yes and a crash on one rare value.
- That a rare value is found when it is not written in the source. Numbers in the code are always tried, others only by chance. It happened in our own test: two ports passed although they took the character `Ⅳ` for a letter and the original did not. The tool now tries that character and refuses both, but it can't try every one.
- That your whole program gets faster. The time is for the function, called from Rust.
- Anything about the original's own time. It is measured by the original's clock and only checked against the wall clock.

### Repository layout

| Path | What it holds |
|---|---|
| `src/` | The tool. `checks.rs` has the checks of `gate`, `blood.rs` runs the compiler, `host.rs` calls the port, `selftest.rs` plants the cheats. |
| `examples/` | Four ports that pass. New code that passes: `split_bill` and `csv_sum`. New code without the gate: `csvstat`, `closest` and `linkcheck`. `embed` for calling Blood from C and Python, and a probe for traps. |
| `AGENTS.md`, `docs/llm/`, `skills/`, `recipes/` | What agents read, and Blood code to copy. |
| `llms.txt`, `llms-full.txt` | An index and all pages in one file, made by `scripts/docs.py make`. |
| `evaluation/` | Six originals in five languages, used to test the pages with fresh agents. |
| `luajit/` | The same work in LuaJIT, Blood and Rust, and [what came out](luajit/README.md). |
| `install.sh`, `install.ps1` | The install scripts. `scripts/test-install.sh` and `scripts/test-install.ps1` try them. |
| `scripts/` | The Linux proof, the Windows compiler build, the page checks, the release packer and the pictures of this page. |
| `docs/*.txt` | Full transcripts from Linux and Windows. |
| `docs/assets/`, `docs/how-it-works*.svg` | The pictures of this page. |

### Tests

```sh
cargo test                             # the tool's own tests, no Blood compiler needed
blood-anything selftest                # 6 honest projects and 51 cheats, needs the compiler
                                       # and up to 1 GB in the temporary folder, removed at the end
python3 scripts/docs.py check          # compiles every Blood example in the pages for agents, on Linux
python3 scripts/docs.py make --check   # llms.txt, llms-full.txt and the token counts are up to date
python3 scripts/notices.py --check     # THIRD-PARTY-NOTICES.md has the licence of every linked crate
```

On a Linux x86-64 machine, `scripts/cloud.sh setup` fetches the pinned compiler and checks its checksum, and `scripts/cloud.sh proof` runs every command on the examples. `scripts/windows.ps1` does the same on Windows.

### Rebuilding the pictures

The diagrams and the layouts of the banner are drawn by [`scripts/pictures.py`](scripts/pictures.py). It names the two fonts it needs and where to get them. The banner itself moves: [`scripts/banner/`](scripts/banner/README.md) draws it with shaders and says how to make it again. The film under "The idea in 30 seconds" comes from [`scripts/explainer/`](scripts/explainer/README.md).

### Known limits

- A port or a new library is one pure function at a time. Files, the clock, random numbers and shared state stay outside.
- A new program under the gate has no network, no clock and starts no other program. Without the gate Blood can do more: [new.md](docs/llm/new.md).
- New code has no bundle: it is checked on the system where it is built. Its speed is not checked.
- A `package.lock` that holds Blood's own package `http` fits one system only. The one in `examples/linkcheck` is from Linux, so on Windows run `blood pkg lock` there once.
- An agent that breaks its finished code, locks the examples and repairs it again gets past the lock. The history in Git shows it, the tool does not.
- Packing lists and text for a call can cost more than the function. An export of your own with plain numbers avoids that, and `gate` does not check such an export.
- On Linux x86-64 the kernel stops a port or a library from opening files, using the network and starting programs while it is checked. Deleting and renaming files is not stopped. A new program is not held back at all, and on Windows nothing is.
- A Windows report from `gate --bundle` trusts that `blood check` and `blood test` passed on Linux, and says so.
- Speed is measured on your machine at that moment. A busy machine gives other numbers.

### Planned for 0.3.1

- **Say when a port's recording is weak.** For new code the gate plants mistakes to see whether the examples notice them. For ports it does not. In an early test on the example `basket`, six planted mistakes sat in lines that none of its 509 recorded inputs tests, such as a discount code with a letter in its number. The gate also tries fresh inputs, but its PASS doesn't tell you about such lines. 0.3.1 closes the gaps in `basket` and adds a note for ports.
- **Excuse a missed mistake with a reason.** Sometimes two answers to an input are both right. Today an example has to settle which one counts. 0.3.1 may accept a written reason for a few of them, and list it in the report.
- **A script for maintainers** that tries a new version of Blood.

### Credits and licenses

blood-anything is MIT licensed. See [LICENSE](LICENSE). The method follows [rust-anything](https://github.com/erkamyaman/rust-anything) and [rattle-anything](https://github.com/fatihuzuntas/rattle-anything), both MIT. No code was copied from them.

It builds on [libloading](https://github.com/nagisa/rust_libloading), [serde_json](https://github.com/serde-rs/json), [sha2](https://github.com/RustCrypto/hashes) and, on Linux, [libc](https://github.com/rust-lang/libc). `Cargo.lock` pins their versions. The list of standard library functions in `docs/llm/std.md` was printed by the Blood compiler, whose MIT notice is in [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md). The letters in the pictures are drawn from [League Gothic](https://github.com/theleagueof/league-gothic) and [JetBrains Mono](https://github.com/JetBrains/JetBrainsMono), both under the SIL Open Font License.
