#!/usr/bin/env bash
# On Linux: makes the Windows objects of the Blood compiler itself, from the release's own source.
# scripts/windows-compiler.ps1 links them on a Windows PC. Needs the pinned Blood, Clang 16+ and about 20 GB of disk.
set -euo pipefail
cd "$(dirname "$0")/.."
VER=0.0.19
BLOOD=${BLOOD:-$HOME/blood-$VER/blood}
OUT=$PWD/target/win/compiler
SRC=$HOME/blood-src
[ -d "$SRC/.git" ] || git clone -q --depth 1 --branch v$VER https://github.com/anomalyco/blood.git "$SRC"
cd "$SRC"
git log -1 --format='source: %H'
rm -rf "$HOME/ir-win"
# Checking the whole repository needs more than 8 GB of memory; recording the files is enough for one program.
if [ "$(awk '/MemTotal/ {print int($2 / 1048576)}' /proc/meminfo)" -lt 15 ] && [ ! -e /swapfile-blood ]; then
  sudo -n fallocate -l 16G /swapfile-blood && sudo -n chmod 600 /swapfile-blood && sudo -n mkswap -q /swapfile-blood && sudo -n swapon /swapfile-blood
fi
time "$BLOOD" load --stage-only .
# Fewer workers use less memory.
[ "$(nproc)" -gt 4 ] || export BLOOD_JOBS=2
time "$BLOOD" build blood.drive.main --emit ir --target x86_64-pc-windows-msvc -o "$HOME/ir-win"
rm -rf "$OUT"; mkdir -p "$OUT"
ls "$HOME/ir-win" | wc -l
cp "$HOME"/ir-win/bootstrap.ps1 "$HOME"/ir-win/MANIFEST.txt "$OUT"/
cd "$HOME/ir-win"
time ls ./*.ll | xargs -P "$(nproc)" -I{} sh -c 'clang -c -O2 -Wno-override-module -fms-runtime-lib=dll --target=x86_64-pc-windows-msvc "$1" -o "$2/$(basename "$1" .ll).obj"' _ {} "$OUT"
ls "$OUT" | wc -l; du -sh "$OUT"
echo "windows compiler objects: done"
