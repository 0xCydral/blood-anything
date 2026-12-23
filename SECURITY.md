# Security

## Report a problem

Use [Report a vulnerability](https://github.com/0xCydral/blood-anything/security/advisories/new) in the Security tab. Only the maintainer sees it. Please don't open a public issue first.

Say what an attacker controls, what happens, and how to repeat it. This is a small project, so there is no promise about the time of an answer. Only the newest version gets fixes.

## What to know before you run it

- **A project folder is code.** `record`, `diff`, `fuzz`, `bench` and `gate` start the program named under `"original"` in `blood-anything.json`, with your rights. Read a project from someone else first.
- **Only a port or a library is held back, and only on Linux x86-64.** There the kernel stops it from opening files, using the network and starting programs while it is checked. It can still delete or rename files. A new program always runs with your rights, and on Windows so does everything.
- **A `PASS` is about answers, not about safety.** It does not say that a port is free of harm.
- **Blood itself is an early pre-alpha.** Its makers say that its cryptography and TLS are unaudited and not for production.

## What counts

- A port that gets out of the block on Linux while it is checked.
- A project file that makes the tool write or delete outside the folders you named.
- A port made to deceive that still gets a `PASS`. A wrong `PASS` by accident is a normal bug: use the [form](https://github.com/0xCydral/blood-anything/issues/new?template=wrong-pass.yml).

Problems in the Blood compiler belong to [its own project](https://github.com/anomalyco/blood).
