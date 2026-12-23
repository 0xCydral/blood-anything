#!/usr/bin/env bash
# On Linux, after scripts/windows-compiler.sh: does a compiler built from the source write the same Windows code
# as the release did? This says nothing about running blood.exe itself: that takes a Windows PC.
set -euo pipefail
BLOOD=${BLOOD:-$HOME/blood-0.0.19/blood}
export BLOOD_JOBS=${BLOOD_JOBS:-3}
[ -s "$HOME/ir-win/MANIFEST.txt" ] || { echo "run scripts/windows-compiler.sh first"; exit 1; }
cd "$HOME/blood-src"
git diff --quiet HEAD || { echo "the source was changed"; exit 1; }
git log -1 --format='source: %H'
mkdir -p "$HOME/stage1"; rm -rf "$HOME/stage1/blood" "$HOME/ir-again"
time "$BLOOD" build blood.drive.main -o "$HOME/stage1/blood"
"$HOME/stage1/blood" --version
"$HOME/stage1/blood" load --stage-only .
time "$HOME/stage1/blood" build blood.drive.main --emit ir --target x86_64-pc-windows-msvc -o "$HOME/ir-again"
cmp "$HOME/stage1/blood" "$BLOOD" > /dev/null && echo "the rebuilt compiler is the same file as the release" || echo "the rebuilt compiler is another file than the release"
total=$(ls "$HOME"/ir-win/*.ll | wc -l); again=$(ls "$HOME"/ir-again/*.ll | wc -l); same=0
for f in "$HOME"/ir-win/*.ll; do
  if cmp -s "$f" "$HOME/ir-again/$(basename "$f")"; then same=$((same + 1)); else echo "differs: $(basename "$f")"; fi
done
echo "$same of $total Windows code files are the same; the rebuilt compiler wrote $again"
[ "$same" = "$total" ] && [ "$again" = "$total" ]
