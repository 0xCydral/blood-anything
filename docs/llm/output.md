# What the tool prints, and `--json`

Answers: how a program or an agent reads the result. Lost the thread? `blood-anything -C DIR next` looks at the files and names the one next step.

On screen a passing check is one line, and a failure shows at most five cases, the shortest inputs first. Every case and log line is in
`DIR/.work/COMMAND.json`. `--json`, anywhere on the command line, prints one object on one line instead of text.

| Field | Meaning |
|---|---|
| `schema` | 1. It rises only when a field changes its meaning or goes away; new fields may appear |
| `command` | the command that ran |
| `verdict` | `pass` (only from `gate`), `ok`, `fail`, `error` (wrong usage) or `no_compiler` |
| `exit` | the exit code: 0 fine, 1 failed or could not be checked, 2 wrong usage, 3 no compiler |
| `message` | one line, when the command has no checks or stopped early |
| `checks` | a list, see below |
| `not_tested` | what this result does not cover. Pass it on when you report a PASS |
| `data` | numbers of the command: `seed`, `speed`, `recorded`, `compiler`, `library` |
| `todo` | what to change first, with file and line; `null` when nothing |
| `next` | the exact command to run after that; `null` when the port is done |
| `details` | the file with everything |

One check:

| Field | Meaning |
|---|---|
| `name` `state` `summary` | `state` is `pass`, `fail` or `not_run`. **`not_run` is never a pass** |
| `cause` | a compiler code, a trap, or `likely ...`: a pattern in the wrong answers, a hint and not a finding |
| `fix` `at` | what to change, and `port/src/port.blood:12` |
| `counts` | `tried same wrong refused untried`, or for `speed` the times in ns |
| `cases` | up to five of `{"args", "expected", "actual"}`; `"error"` instead of `"actual"` when the port stopped. `"cut": true` when shortened |
| `cases_total` `log` | how many cases the details file has; the first lines of the compiler |

For a port `gate` runs these checks: `recording` (unchanged, and the original still agrees), `literals` (no copied answers), `sources` (no way out of the
port), `build`, `recursion`, `recorded`, `held-out` (fresh inputs), `speed`, `unchanged` (no file changed meanwhile).
A failed `held-out` puts `--seed N` into `next`, so the same inputs come again. A pass with `--seed` asks for one more run without it.

For new code `gate` runs: `sources`, `literals`, `build`, `recursion`, `examples`, `fresh` (2,000 new inputs for a library, 300 for a program, each twice), `rules`, `strength` (planted mistakes, up to 100 in a library and 60 in a program, only when all others pass) and
`unchanged`. In `strength` a mistake that nothing noticed is a case `{"at", "change", "args"}`, without the program's own answer, and a place that no input reaches is `{"at", "change"}`. Its `counts` are `planted possible caught
missed percent same refused accepted_not_caught tests_only_unnoticed`.
