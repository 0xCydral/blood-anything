# For maintainers

## Making a release

1. `Cargo.toml`, `install.sh`, `install.ps1` and a dated entry in `CHANGELOG.md` name the same version.
2. Write the notes of the release in `docs/releases/vX.Y.Z.md`, with [the last one](releases/v0.3.0.md) as the pattern: what is new, how to install, the table of files. This file becomes the text of the release. Packages are signed since 0.3.1, so below the table of files goes this line: "Check where a package was built: `gh attestation verify FILE -R 0xCydral/blood-anything`." Check the notes with:

   ```sh
   scripts/release-notes.sh vX.Y.Z
   ```

3. Make sure the last run of `ci` on `main` is green, and run `blood-anything selftest` on Windows by hand.
4. Tag that commit and push the tag. The workflow `release` refuses the tag when a version differs or the notes are missing. Otherwise it tests, builds both packages, signs where they were built, and makes a complete **draft**: packages, checksums and notes. It publishes nothing.
5. Search every file for traces of the machine it was built on. No user name, machine name or private path goes out:

   ```sh
   node scripts/scan-package.mjs FOLDER-OR-ZIP     # exit 1 and a list when it finds something
   ```

   Rust writes the builder's home folder into a program. So the tool's packages come from the workflow and never from a private PC.
6. Look at the draft, publish it, then download every file from outside and compare it with `SHA256SUMS.txt`. Run `gh attestation verify FILE -R 0xCydral/blood-anything` on both packages too. It proves which workflow and commit made a file, not that the code is good.

## The Blood compiler for Windows

Not part of any release yet. In a check on a private PC the compiler wrote 278 of its 279 files the same as the official release; the other file also records which Clang was used. For 0.3.1 it is to be built and checked on a GitHub runner with the same Clang, and published only if all files are the same.

Blood has no Windows release, so ours is a stopgap with "unofficial" in its name. On a Linux machine with 16 GB of memory and then on a Windows PC:

```text
scripts/windows-compiler.sh                                               Linux: Blood's own release makes the Windows objects
scripts\windows-compiler.ps1 -Llvm C:\LLVM -Work D:\blood-native          Windows: links them and builds the standard library
scripts\windows-compiler-check.ps1 -Llvm C:\LLVM -Work D:\blood-native    Windows: the compiler compiles itself, every file is compared
scripts\windows-package.ps1 -Llvm C:\LLVM -Work D:\blood-native           Windows: packs it and tries the package in a new folder
```

Rules for it:

- It goes into a release as a file of its own, with a line in the notes and in `SHA256SUMS.txt`. The first line of those notes says that it is not made or supported by the makers of Blood, and that anybody can build it with these scripts instead.
- The source is Blood's tag, unchanged. The package names the commit.
- If the check finds a file that differs, the package is not published.
- The package holds Blood's licence and notices, `UNOFFICIAL-BUILD.txt` and a SHA-256 for every file. No file of LLVM or Microsoft is in it. The script stops if it finds one.
- Libraries built with one compiler do not fit another. `blood.exe` and its `std-store` always go out together.

**When Blood publishes its own Windows release, ours goes:**

1. Let `install.ps1` fetch theirs, with the checksum from their release written into the script.
2. Run the gates and the selftest with it on Windows, and put its SHA-256 beside the Linux one in `src/blood.rs`.
3. Delete our compiler file from every release, take its line out of `SHA256SUMS.txt`, and say so in the release text and the changelog.
4. Remove the four `windows-compiler*` and `windows-package` scripts and this section.

## For 0.3.1, in this order

1. **Change the answer, not the code.** For fresh inputs the gate changes the answer a little and asks the rules. When none objects and no example has the input, the report names the shortest such input. This does not depend on how the code is written, so it comes first. A note and not a failure, because many honest rules are loose.
2. More spellings for planted mistakes: the arms of a `match` on `cmp`, `checked_sub` with `catch`, the start and the end of a range.
3. The gate for ports tells when a recording is weak, and the gaps in `basket` are closed.
4. The compiler for Windows from a workflow on a GitHub runner, see above.
5. A script that tries a new version of Blood.
