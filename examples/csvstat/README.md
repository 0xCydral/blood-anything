# csvstat

A command-line program, written for this repository by an agent that had only the skill [`blood`](../../skills/blood/SKILL.md). It summarizes a CSV file column by column: empty cells, numbers, and their minimum, mean and maximum.

```sh
blood test
blood build csvstat.main -o csvstat.out
./csvstat.out sample.csv                  # or: ./csvstat.out --json < sample.csv
```

| File | Shows how to |
|---|---|
| `main.blood` | read a file or standard input, print, and turn every kind of failure into a message and an exit code |
| `args.blood` | read options by hand |
| `csv.blood` | read text byte by byte, with quoted cells |
| `stats.blood` | keep "no number" apart from 0, with `Option<f64>` |
| `report.blood` | write text and JSON |

Exit codes: 0 done, 1 the input cannot be read or a row has the wrong number of cells, 2 wrong command line. The text output is separated by tabs, so a tab inside a column name breaks its line; `--json` has no such limit.

Compared with Python's `float` on 120 random files, 19 of them broken on purpose: no difference.
