#!/usr/bin/env bash
# Tries install.sh in a throw-away folder, against a release served on this machine. Needs dist/ from scripts/release.sh.
#   scripts/test-install.sh          seconds, no network
#   scripts/test-install.sh real     also the real thing: Blood's archive, and the source build while there is no release
set -euo pipefail
cd "$(dirname "$0")/.."
root=$PWD
ver=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | sed -n 1p)
name=blood-anything-$ver-linux-x86_64.tar.gz
t=$(mktemp -d)
server=
trap '[ -z "$server" ] || kill "$server"; rm -rf "$t"' EXIT
fail() { echo "FAIL: $*"; echo "--- last output"; cat "$t/out"; exit 1; }
ok() { echo "ok    $*"; }
has() { grep -qF -- "$1" "$t/out" || fail "the output does not say: $1"; }
# run EXIT ARGS..: install.sh the way people run it
run() { local want=$1 got=0; shift; sh "$root/install.sh" "$@" > "$t/out" 2>&1 || got=$?; [ "$got" = "$want" ] || fail "exit code $got, not $want"; }

mkdir -p "$t/www/v$ver" "$t/bin" "$t/fake"
cp "dist/$name" "$t/www/v$ver/"
(cd "$t/www/v$ver" && sha256sum "$name" > SHA256SUMS.txt)
port=$((20000 + RANDOM % 20000))
python3 -m http.server "$port" --bind 127.0.0.1 --directory "$t/www" > /dev/null 2>&1 & server=$!
for _ in 1 2 3 4 5 6 7 8 9 10; do curl -fs "http://127.0.0.1:$port/" > /dev/null && break; sleep 0.3; done

# A stand-in for the compiler and for Clang: these cases are about the script.
printf '#!/bin/sh\necho "blood 0.0.19 (#test)"\n' > "$t/fake/blood"
printf '#!/bin/sh\necho "Ubuntu clang version 18.1.3"\n' > "$t/fake/clang"
printf '#!/bin/sh\necho "Ubuntu clang version 14.0.0"\n' > "$t/fake/old-clang"
chmod +x "$t/fake"/*
export HOME=$t/home BLOOD_ANYTHING_RELEASES=http://127.0.0.1:$port BLOOD=$t/fake/blood BLOOD_CC=$t/fake/clang
mkdir -p "$HOME"
unset BLOOD_ANYTHING_HOME BLOOD_ANYTHING_BIN
home=$HOME/.local/share/blood-anything bin=$HOME/.local/bin

run 0; has "installed blood-anything ($ver)"; has "kept      Blood 0.0.19"; has "kept      Clang 18"; has 'export PATH='
"$bin/blood-anything" help > /dev/null || fail "the installed program does not start"
[ -z "$(find "$home" -name 'tmp.*')" ] || fail "the temporary folder is still there"
[ -z "$(find "$HOME" -maxdepth 1 -type f)" ] || fail "a file was written into the home folder"
ok "installs a release"
run 0; has "kept      blood-anything $ver"; ok "keeps what is there"
sh < "$root/install.sh" > "$t/out" 2>&1 || fail "it stopped"; has "kept      blood-anything $ver"; ok "works through a pipe"
BLOOD_CC=$t/none run 0; has "CLANG IS MISSING"; ok "says that Clang is missing"
BLOOD_CC=$t/fake/old-clang run 0; has "CLANG IS TOO OLD: this is 14"; ok "says that Clang is too old"
run 0 uninstall; [ ! -e "$home" ] && [ ! -L "$bin/blood-anything" ] && [ -x "$BLOOD" ] || fail "uninstall left something, or took too much"; ok "uninstalls only its own files"
run 0 uninstall; has "nothing of this script"; ok "uninstalls twice without harm"
# A compiler of one's own, outside the folder: the link to it is ours, the compiler is not.
run 0; [ "$(readlink "$bin/blood")" = "$BLOOD" ] || fail "no link to the compiler"
(unset BLOOD; PATH=$bin:$PATH; run 0; has "kept      Blood 0.0.19"; "$bin/blood" --version | grep -q "^blood 0.0.19") || fail "a second install broke the link to the compiler"
run 0 uninstall; [ ! -L "$bin/blood" ] && [ ! -L "$bin/blood-anything" ] && "$BLOOD" --version > /dev/null || fail "uninstall left a link, or took the compiler"
ln -s "$BLOOD" "$bin/blood"; run 0; run 0 uninstall; [ -L "$bin/blood" ] || fail "uninstall removed a link it did not make"; rm "$bin/blood"
run 0; ln -sf "$t/fake/clang" "$bin/blood"; run 0 uninstall; [ -L "$bin/blood" ] || fail "uninstall removed a link that was changed since"; rm "$bin/blood"
ok "removes its link to a compiler of others, and no other link"
# Two installations. The command that the script prints for the second is run later, when nothing is set any more.
run 0; own=$t/own/tool
BLOOD_ANYTHING_HOME=$own BLOOD_ANYTHING_BIN=$t/own/links run 0
printed=$(sed -n 's/^Remove it: //p' "$t/out"); (cd / && sh -c "$printed") > "$t/out" 2>&1 || fail "the printed command stopped"
[ ! -e "$own" ] && [ ! -L "$t/own/links/blood-anything" ] || fail "the printed command left something of its own installation"
"$bin/blood-anything" help > /dev/null || fail "the printed command removed another installation"
ok "the printed command removes its own installation and no other"
echo mine > "$home/notes"; mkdir "$home/bin/more"; echo mine > "$home/bin/more/file"
run 0 uninstall; has "not from this script"; has notes
[ "$(cat "$home/notes" "$home/bin/more/file")" = "mine
mine" ] && [ ! -e "$home/bin/blood-anything" ] && [ ! -e "$home/version" ] || fail "uninstall deleted a file it did not make, or left its own"
rm -r "$home"; ok "uninstall leaves files of others in its folder"
mkdir -p "$home"; echo mine > "$home/file"; run 1; has "not from this script"; run 0 uninstall; [ -f "$home/file" ] || fail "it deleted a file it did not make"; rm -r "$home"; ok "leaves a folder of others alone"
echo mine > "$bin/blood-anything"; run 0; has "not from this script"; [ "$(cat "$bin/blood-anything")" = mine ] || fail "it replaced a file it did not make"; run 0 uninstall; [ -f "$bin/blood-anything" ] || fail "uninstall deleted a file it did not make"; rm "$bin/blood-anything"; ok "leaves a program of others alone"
sed -i 's/^./0/; s/^\(.\)./\10/' "$t/www/v$ver/SHA256SUMS.txt"; run 1; has "SHA-256"; [ ! -e "$home/bin/blood-anything" ] || fail "it installed a file with a wrong checksum"; ok "refuses a wrong checksum"
kill "$server"; wait "$server" 2> /dev/null || :; server=
run 1; has "cannot reach"; ok "stops without a network"
run 1 something; has "unknown word"; ok "refuses an unknown word"

[ "${1:-}" = real ] || exit 0
unset BLOOD_ANYTHING_RELEASES BLOOD BLOOD_CC
export CARGO_HOME=${CARGO_HOME:-$(getent passwd "$(id -un)" | cut -d: -f6)/.cargo} RUSTUP_HOME=${RUSTUP_HOME:-$(getent passwd "$(id -un)" | cut -d: -f6)/.rustup}
PATH=$(printf %s "$PATH" | tr : '\n' | while read -r d; do [ -x "$d/blood" ] || printf '%s:' "$d"; done | sed 's/:$//')
run 0; cat "$t/out"; has "installed Blood 0.0.19"
PATH=$bin:$PATH
blood --version
blood-anything doctor
cp -r examples/isqrt "$t/isqrt"; blood-anything -C "$t/isqrt" gate | tail -1 | tee "$t/out"; has PASS
run 0; has "kept      Blood 0.0.19"; blood --version || fail "a second install broke the link to the compiler"
echo mine > "$home/blood-0.0.19/notes"
run 0 uninstall; [ "$(find "$home" -type f)" = "$home/blood-0.0.19/notes" ] || fail "uninstall left something of the compiler, or took a file of others: $(find "$home" | head)"
rm -r "$home"
ok "the real thing: compiler fetched, gate passed, all removed"
