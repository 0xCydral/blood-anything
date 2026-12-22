#!/usr/bin/env bash
# Runs everything on one Linux x86-64 machine: fetches the pinned compiler, proves the tool, makes the Windows bundles.
# Usage: scripts/cloud.sh setup | proof | windows
set -euo pipefail
cd "$(dirname "$0")/.."
VER=0.0.19
SHA=1ed9c1a22f26a5de04901a0cd2ac4e5dc86fc74dc1151231d30cc01f88a1b9c8
HOME_DIR=$HOME/blood-$VER
export BLOOD=$HOME_DIR/blood
BA=target/release/blood-anything

setup() {
  uname -m; grep -m1 'model name' /proc/cpuinfo; ldd --version | head -1
  grep -qw avx2 /proc/cpuinfo && grep -qw bmi2 /proc/cpuinfo || { echo "no AVX2/BMI2 here"; exit 1; }
  if [ ! -x "$BLOOD" ]; then
    mkdir -p "$HOME/blood-dl"; cd "$HOME/blood-dl"
    base=https://github.com/anomalyco/blood/releases/download/v$VER
    curl -fsSLO --proto '=https' "$base/blood-$VER-linux-x86_64.tar.gz"
    curl -fsSLO --proto '=https' "$base/SHA256SUMS.txt"
    # Both must agree: the release's own list, and the sum written here beforehand.
    grep "  blood-$VER-linux-x86_64.tar.gz\$" SHA256SUMS.txt | sha256sum -c -
    echo "$SHA  blood-$VER-linux-x86_64.tar.gz" | sha256sum -c -
    stat -c '%s bytes' "blood-$VER-linux-x86_64.tar.gz"
    if tar tzf "blood-$VER-linux-x86_64.tar.gz" | grep -E '(^/|(^|/)\.\.(/|$))'; then echo "bad path in archive"; exit 1; fi
    mkdir -p "$HOME_DIR"; tar xzf "blood-$VER-linux-x86_64.tar.gz" -C "$HOME_DIR"
    cd - > /dev/null
  fi
  "$BLOOD" --version; sha256sum "$BLOOD"
  if ! command -v clang > /dev/null; then
    (sudo -n apt-get update -qq && sudo -n apt-get install -y -qq clang lld) > /tmp/apt.log 2>&1 || { tail -5 /tmp/apt.log; exit 1; }
  fi
  clang --version | head -1
  cargo build --release --bins --examples 2>&1 | tail -3
}

# The plain exports, on this machine and as Windows objects.
probe() {
  rm -rf target/probe; mkdir -p target/probe; cp -r examples/trap_probe target/probe/ws
  local out=$PWD/target/probe
  (cd target/probe/ws && "$BLOOD" check && "$BLOOD" test && "$BLOOD" build probe --emit cdylib --emit-header "$out/probe.h" -o "$out/libprobe.so")
  # Running out of stack is expected to end a process, so each depth gets its own.
  target/release/examples/trap_probe "$out/libprobe.so"
  target/release/examples/trap_probe "$out/libprobe.so" threads
  for what in call trap heap heap-trap heap-leave; do for how in unload keep; do
    local c=0; target/release/examples/trap_probe "$out/libprobe.so" end $what $how || c=$?
    echo "end after $what, library $how: exit $c"
  done; done
  for n in 1000 100000000; do
    target/release/examples/trap_probe "$out/libprobe.so" deep $n && echo "deep $n: exit 0" || echo "deep $n: exit $?"
  done
  (cd target/probe/ws && "$BLOOD" build --emit-ir probe --cdylib --target x86_64-pc-windows-msvc -o "$out/ir")
  rm -rf target/win/probe; mkdir -p target/win/probe
  for ll in "$out"/ir/*.ll; do
    clang -c -O2 -Wno-override-module -fms-runtime-lib=dll --target=x86_64-pc-windows-msvc "$ll" -o "target/win/probe/$(basename "$ll" .ll).obj"
  done
  ls -l "$out/ir" target/win/probe
}

# Every command on both examples, with its exit code. A failing step does not hide the next one.
proof() {
  local bad=0
  say() { echo; echo "\$ blood-anything $*"; "$BA" "$@" 2>&1 || { local c=$?; echo "[exit $c]"; bad=1; }; }
  say -C examples/isqrt doctor
  rm -rf target/new; say -C target/new init add '(a: u64, b: u64) -> u64'
  # The untimed commands of both examples run side by side; everything that measures time runs alone.
  mkdir -p target/log
  local jobs=()
  for e in isqrt weighted_mean all_types; do
    (
      say -C examples/$e record
      say -C examples/$e build --windows "$PWD/target/win/$e"
      say -C examples/$e diff
      say -C examples/$e fuzz --count 20000
      exit $bad
    ) > target/log/$e.txt 2>&1 &
    jobs+=($!)
  done
  for j in "${jobs[@]}"; do wait "$j" || bad=1; done
  cat target/log/isqrt.txt target/log/weighted_mean.txt target/log/all_types.txt
  for e in isqrt weighted_mean all_types; do
    say -C examples/$e bench
    say -C examples/$e gate
  done
  say selftest
  echo; echo '$ BLOOD=/no/such/blood blood-anything -C examples/isqrt gate'
  BLOOD=/no/such/blood "$BA" -C examples/isqrt gate 2>&1 && { echo "MUST NOT PASS"; bad=1; } || echo "[exit $?]"
  return $bad
}

case ${1:-} in
  setup) setup ;;
  probe) probe ;;
  proof) proof ;;
  *) echo "usage: $0 setup|probe|proof"; exit 2 ;;
esac
