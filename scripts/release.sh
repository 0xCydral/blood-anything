#!/usr/bin/env bash
# Builds the tool for the machine it runs on and packs it: Linux, or Windows in Git Bash.
# Result: dist/blood-anything-VERSION-HOST.tar.gz or .zip, and its SHA-256.
set -euo pipefail
cd "$(dirname "$0")/.."
ver=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | sed -n 1p)
case "$(uname -s)" in
  Linux) host=linux-x86_64 exe='' ;;
  MINGW*|MSYS*) host=windows-x86_64 exe=.exe ;;
  *) echo "no release for $(uname -s)"; exit 1 ;;
esac
# On a shared machine a wrapper may start cargo, for example to wait for a free slot.
[ -n "${SKIP_BUILD:-}" ] || cargo build --release --locked --bin blood-anything
name=blood-anything-$ver-$host
rm -rf "dist/$name"; mkdir -p "dist/$name/docs"
cp "${CARGO_TARGET_DIR:-target}/release/blood-anything$exe" LICENSE THIRD-PARTY-NOTICES.md CHANGELOG.md AGENTS.md "dist/$name/"
# The notices of Rust's standard library come with the compiler that built this program.
cp "$(rustc --print sysroot)/share/doc/rust/COPYRIGHT-library.html" "dist/$name/COPYRIGHT-rust-library.html"
cp -r docs/llm "dist/$name/docs/"; cp -r skills "dist/$name/"
"dist/$name/blood-anything$exe" help > /dev/null
cd dist
if [ -n "$exe" ]; then
  rm -f "$name.zip"; /c/Windows/System32/tar.exe -a -cf "$name.zip" "$name"; sha256sum "$name.zip"
else
  tar czf "$name.tar.gz" "$name"; sha256sum "$name.tar.gz"
fi
