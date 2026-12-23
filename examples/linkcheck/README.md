# linkcheck

A program that uses files and the network, written for this repository by an agent that had only the skill [`blood`](../../skills/blood/SKILL.md). It reports broken links in the Markdown files of a folder.

```sh
blood pkg fetch                                   # once: Blood's own package `http`. On Windows: blood pkg lock
blood test                                        # needs no disk and no network
blood build linkcheck.main -o linkcheck.out
./linkcheck.out ../..                             # files and headings
./linkcheck.out --web ../..                       # also asks http and https addresses, 8 at a time
```

| File | Shows how to |
|---|---|
| `package.blood` | add a package and give it exactly the rights it asks for |
| `page.blood`, `target.blood` | keep the hard part pure: no rights, tested with plain text |
| `files.blood` | walk a folder, and test that with a disk in memory |
| `web.blood` | send several requests at the same time, with a time limit, and test that without a network |
| `main.blood` | wire the services together |

The `package.lock` here is from Linux. Windows computes another checksum for `http` (`package hash mismatch`), so there `blood pkg lock` makes a new one; don't commit it.

Exit codes: 0 all fine, 1 broken links, 2 wrong command line or an unreadable folder.

Tested on this repository's pages: of 74 local links, 33 were broken on purpose, and exactly those 33 were reported. Folders with copies and caches (`.git`, `.blood`, `node_modules`, `target`) are left out. Not covered: reference links (`[a]: x`), HTML anchors, and code spans over several lines. Blood's TLS is unaudited and speaks TLS 1.3 only, so an older server is reported as broken.
