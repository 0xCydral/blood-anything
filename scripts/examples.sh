#!/usr/bin/env bash
# Builds, tests and runs the three finished examples that are not ports: a program, a library for other languages, and
# a program that uses files and the network. Linux only. Usage: scripts/examples.sh [csvstat|closest|linkcheck]...
#
# Nothing here asks a web site for anything. Two downloads happen: the compiler fetches its own package `http` at the
# commit and hash that examples/linkcheck/package.lock names, and closest needs LLVM 19 or newer for WebAssembly.
set -euo pipefail
cd "$(dirname "$0")/.."
export BLOOD=${BLOOD:-$HOME/blood-0.0.19/blood}
OUT=$PWD/target/examples
mkdir -p "$OUT"

# A clean copy, so that nothing is left between the sources.
fresh() {
  local from=$PWD/examples/$1
  rm -rf "${OUT:?}/$1"; cp -r "$from" "$OUT/$1"; cd "$OUT/$1"
  if [ -f package.lock ]; then "$BLOOD" pkg fetch; cmp package.lock "$from/package.lock"; fi
  "$BLOOD" check; "$BLOOD" test
}

# want CODE COMMAND..: the command must end with exactly this exit code.
want() {
  local code=$1 got=0; shift
  "$@" > out.txt 2> err.txt || got=$?
  [ "$got" = "$code" ] || { echo "exit $got instead of $code: $*"; head -20 out.txt err.txt; exit 1; }
}

csvstat() (
  fresh csvstat
  "$BLOOD" build csvstat.main -o csvstat.out
  want 0 ./csvstat.out sample.csv; cat out.txt
  want 0 ./csvstat.out --json sample.csv; python3 -c 'import json; print(len([json.loads(l) for l in open("out.txt")]), "columns")'; cp out.txt from-file.json
  want 0 ./csvstat.out --json < sample.csv; cmp out.txt from-file.json
  want 1 ./csvstat.out no-such-file.csv
  want 2 ./csvstat.out --no-such-option
  echo "csvstat: ok"
)

closest() (
  llvm=$(ls -d /usr/lib/llvm-* 2> /dev/null | sort -t- -k2 -n | tail -1)
  version=${llvm##*-}
  if [ -z "$llvm" ] || [ "$version" -lt 19 ] || [ ! -x "$llvm/bin/wasm-ld" ]; then
    echo "closest needs Clang 19 or newer with wasm-ld (apt-get install clang-19 lld-19)"; exit 1
  fi
  fresh closest
  "$BLOOD" build closest --emit cdylib -o libclosest.so
  BLOOD_CC=$llvm/bin/clang BLOOD_WASM_LD=$llvm/bin/wasm-ld "$BLOOD" build closest --target wasm32-unknown-unknown --emit cdylib -o closest.wasm
  python3 closest.py
  node closest.mjs
  python3 compare.py
  echo "closest: ok"
)

linkcheck() (
  repo=$PWD
  fresh linkcheck
  "$BLOOD" build linkcheck.main -o linkcheck.out
  # Every page of this repository, without what builds leave behind.
  mkdir tree; tar -C "$repo" --exclude=./target --exclude=./dist --exclude=./.git --exclude=.work --exclude=.blood -cf - . | tar -C tree -xf -
  want 0 ./linkcheck.out tree
  mkdir pages
  printf '# One\n\n[good](two.md#second-part) [gone](three.md) [no heading](two.md#third-part)\n' > pages/one.md
  printf '# Two\n\n## Second part\n\n[back](one.md)\n' > pages/two.md
  want 1 ./linkcheck.out pages; cat out.txt
  grep -q 'three.md' out.txt && grep -q 'third-part' out.txt && ! grep -q 'second-part' out.txt
  want 2 ./linkcheck.out no-such-folder
  echo "linkcheck: ok"
)

[ $# -gt 0 ] || set -- csvstat closest linkcheck
for e in "$@"; do echo "== $e"; "$e"; done
