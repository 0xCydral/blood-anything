# Contributing

The most useful contribution is a port that says `PASS` although it is wrong.

## Report a problem

- `gate` says `PASS`, and the port answers differently from the original: use the [wrong PASS form](https://github.com/0xCydral/blood-anything/issues/new?template=wrong-pass.yml).
- `gate` refuses a port that is honest and right: use the [refused port form](https://github.com/0xCydral/blood-anything/issues/new?template=refused-port.yml).
- A page says something that Blood 0.0.19 does not do, or an agent went wrong because of it: use the [mistake in a page form](https://github.com/0xCydral/blood-anything/issues/new?template=page-mistake.yml).
- A crash, a hang or anything else: use the [bug report form](https://github.com/0xCydral/blood-anything/issues/new?template=bug-report.yml).
- Something that harms people who run the tool: read [SECURITY.md](SECURITY.md) and do not open an issue.

Reports written by an agent are welcome. Run what you report, and paste the output as it was.

## Change the code

1. Keep a pull request to one change.
2. A new check in `gate` needs a planted cheat in `src/selftest.rs` that only this check refuses. Without one, nobody knows that it works.
3. Run these, and expect all of them to pass:

   ```sh
   cargo test
   blood-anything selftest             # needs the Blood compiler
   blood-anything -C examples/isqrt gate
   ```

4. For the install scripts: `scripts/release.sh`, then `scripts/test-install.sh` on Linux or `scripts\test-install.ps1` on Windows.

Your pull request runs the same checks on Linux, and the tests on Windows too.

The tool sends nothing and needs no network, by design. Raise it in an issue before you change that.

## Change a page

The pages in `docs/llm/` and the skills in `skills/` are read by agents that have never seen Blood. Short beats complete.

1. Every Blood example must compile, and every wrong one must fail with the message beside it. `python3 scripts/docs.py check` proves it, and `python3 scripts/docs.py check FILE` does one page. The top of that script explains the marks.
2. Write only what the compiler does, not what its documentation says. Where the two differ, note it in `docs/llm/evaluation.md`.
3. Every number needs a recorded source in the repository.
4. Run `python3 scripts/docs.py make` afterwards. It rebuilds `llms.txt`, `llms-full.txt` and the token counts.

## Set up

```sh
git clone https://github.com/0xCydral/blood-anything
cd blood-anything
cargo test
cargo run -- doctor
```

`doctor` says how to get the Blood compiler. The layout of the repository is described in the [README](README.md#repository-layout).
