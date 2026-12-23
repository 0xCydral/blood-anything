# Changelog

What changed for people and agents who use blood-anything. Newest first. The version is the one in `Cargo.toml`.

## 0.3.0, 2026-12-23

### Added

- New code gets a judge too. `new` makes a project, `lock` locks examples written before the code, and `gate` checks them, rules on fresh inputs, and whether planted mistakes would be noticed. For one function that only calculates, or a program with arguments, standard input, output and files. No network, clock or other programs, no bundles, and no check of the speed.
- Examples `split_bill` and `csv_sum`: new code that passes the gate.
- The self-test has 52 scenarios: 6 honest projects and 46 cheats, 26 of them for new code.
- `guide skill` and `guide new` print the pages for new work.
- Install scripts: `install.sh` for Linux, with Blood 0.0.19 and its checksum, and `install.ps1` for Windows. Neither script needs special rights, and both can remove it again.
- Release packages for Linux and Windows with SHA-256 sums and the licence notices of everything linked into the program.
- Skill `blood`: write, build, test and debug anything new in Blood, a program or a library. It works without the tool.
- Page `new`: from an idea to a tested program, with files, folders, JSON, threads and the network.
- Example `linkcheck`: a new program that uses files and the network.
- Example `csvstat`: a new command-line program with options, standard input and JSON output.
- Example `closest`: a new library, called from Python and, through WebAssembly, from Node.js. The page `embedding` says how.
- Checks run on every push.
- Contributing guide, security and privacy pages, and forms for issues.

### Changed

- A port must be tried on at least 2,000 fresh inputs, or on every input that its limits allow. A smaller `held_out` in `blood-anything.json` is refused.
- The report says when an original was changed and its answers were recorded again.
- A `.work` folder that is a link is refused, because the tool clears that folder.
- Generated text now holds letters that languages disagree about, such as `Ⅳ`. Two ports of the evaluation that had passed fail with it.
- The README and its pictures, with a moving banner and a film that explains the idea. It now speaks of new programs as well as ports.

### Fixed

- The selftest and every build need far less disk: the compiler's cache is removed after each build, and what a cancelled selftest left behind is removed at the next start.
- The first answer of a program may take its start-up time longer, so a busy machine is no longer taken for an endless loop.
- On Windows, a file that another program still holds after a run, such as a virus scanner, is read again, and the report says so. A different answer is never tried again.
- `scripts/cloud.sh setup` could stop without a message, and the proof then ran an older build.

## 0.2.0, 2026-12-22

- `gate` refuses a port that calls itself, unless `recursion_stack_kb` allows it.
- Every command takes `--json` and names the next step. `next`, `guide` and `doctor` are new.
- Pages for coding agents in `docs/llm/`, checked with the compiler, and the skill `blood-port`.
- Native use on Windows, with a compiler built once from parts made on Linux.

## 0.1.0, 2026-12-22

- `init`, `record`, `build`, `diff`, `fuzz`, `bench`, `gate` and `selftest` for ports of pure functions.
