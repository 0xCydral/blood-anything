# For maintainers

## Making a release

1. `Cargo.toml`, `install.sh`, `install.ps1` and a dated entry in `CHANGELOG.md` name the same version. The workflow `release` refuses a tag where they do not.
2. Bring [release-text.md](release-text.md) and [release-text-without-compiler.md](release-text-without-compiler.md) up to date: versions, links, the table of files.
3. Make sure the last run of `ci` on `main` is green, and run `blood-anything selftest` on Windows by hand.
4. Tag that commit and push the tag. The workflow tests, builds both packages and makes a **draft**. It publishes nothing.
5. Only when the Windows compiler goes out with this release: add it, its checksum and the text to the draft. Otherwise put [release-text-without-compiler.md](release-text-without-compiler.md) in and leave the rest of this step out.

   ```sh
   V=v0.3.0; Z=blood-0.0.19-windows-x86_64-unofficial.zip
   cd "$(mktemp -d)"; cp /path/to/dist/$Z .
   gh release download $V -R 0xCydral/blood-anything -p SHA256SUMS.txt
   sha256sum $Z >> SHA256SUMS.txt
   gh release upload $V -R 0xCydral/blood-anything --clobber $Z SHA256SUMS.txt
   gh release edit $V -R 0xCydral/blood-anything --notes-file /path/to/docs/release-text.md
   ```

6. Search every file for traces of the machine it was built on. No user name, machine name or private path goes out:

   ```sh
   node scripts/scan-package.mjs FOLDER-OR-ZIP     # exit 1 and a list when it finds something
   ```

   Rust writes the builder's home folder into a program. So the tool's packages come from the workflow and never from a private PC.
7. Look at the draft, publish it, then download every file from outside and compare it with `SHA256SUMS.txt`.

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
