# Privacy policy

blood-anything runs on your own machine.

## What it reads

The project folder you name with `-C`, the files listed under `"original"` in its `blood-anything.json`, and the Blood compiler and Clang that it finds or that `BLOOD` and `BLOOD_CC` name.

## What it writes

Files in the project folder: the recording, the build in `.work/` and `.blood/`, and a report. `build --windows DIR` writes to the folder you give. `selftest` uses a temporary folder and removes it. The Blood compiler, which is not part of this tool, may leave a folder of empty lock files in the system's temporary folder, such as `blood-publish-0`. On Linux it also keeps caches in `~/.cache/blood` and `~/.local/state/blood`, and `install.sh uninstall` leaves them.

## What it collects or sends

Nothing. The tool has no telemetry, no accounts and no network code. `doctor` prints a download command and does not run it. Only the install scripts fetch something, from GitHub: this tool, and on Linux the Blood compiler. Without a release they build from the source, and Cargo then fetches the libraries from crates.io.

It starts three programs that are not part of it: the original you name, the Blood compiler and Clang. What they do is up to them. If a coding agent runs the tool, that agent sees the output, and its own privacy policy applies.

## Contact

Questions about this policy: open an issue at https://github.com/0xCydral/blood-anything/issues.

Last updated: 2026-12-22.
