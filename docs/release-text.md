<!-- For 0.3.1, and only if the compiler package goes out with it. Release 0.3.0 uses release-text-without-compiler.md. Take this line out. -->

**The file `blood-0.0.19-windows-x86_64-unofficial.zip` is not made or supported by the makers of Blood.** Blood has no Windows release of its own yet. If you would rather not run our build, [build it yourself with our scripts](https://github.com/0xCydral/blood-anything/blob/v0.3.1/docs/llm/windows.md).

## What is here

| File | What it is |
|---|---|
| `blood-anything-0.3.1-linux-x86_64.tar.gz` | the tool for Linux |
| `blood-anything-0.3.1-windows-x86_64.zip` | the tool for Windows |
| `blood-0.0.19-windows-x86_64-unofficial.zip` | the Blood compiler for Windows, our own build, see above |
| `SHA256SUMS.txt` | the SHA-256 of all three |

On Linux, use [Blood's own release](https://github.com/anomalyco/blood/releases/tag/v0.0.19). How to install: [README.md](https://github.com/0xCydral/blood-anything/blob/v0.3.1/README.md#install). What changed: [CHANGELOG.md](https://github.com/0xCydral/blood-anything/blob/v0.3.1/CHANGELOG.md).

## About the compiler for Windows

- It is built from Blood's source at tag `v0.0.19`, commit `2d107f137191b2c89b36998034017627a48fbf34`, unchanged.
- `UNOFFICIAL-BUILD.txt` in the package says how it was built and what was checked. `SHA256SUMS.txt` in the package lists every file.
- Blood's licence and notices are inside. No part of LLVM is: you need Clang 16 or newer and the Visual Studio C++ Build Tools.
- Unpack it in a folder with a short path, at most 40 characters: Windows normally stops at 260.
- It is not signed, so Windows may warn about it.
- Please report its faults [here](https://github.com/0xCydral/blood-anything/issues), not to the makers of Blood.
- When Blood publishes a Windows release, this file goes and the install script takes theirs.

blood-anything is not affiliated with the makers of Blood. Blood is an early pre-alpha, and its cryptography and TLS are unaudited.
