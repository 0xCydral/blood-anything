#!/bin/sh
# Installs blood-anything, and the Blood compiler it needs, on Linux x86-64. For you alone: no root.
# Download this file, read it, and run it:
#
#   sh install.sh
#   sh install.sh uninstall
#
# Everything goes into BLOOD_ANYTHING_HOME (~/.local/share/blood-anything), with links in BLOOD_ANYTHING_BIN (~/.local/bin).
# It changes no PATH and no shell file. A Blood 0.0.19 that is already there is used and left alone.
set -eu
umask 022

VERSION=0.3.0
REPO=https://github.com/0xCydral/blood-anything
RELEASES=${BLOOD_ANYTHING_RELEASES:-$REPO/releases/download}
BLOOD_VERSION=0.0.19
BLOOD_URL=https://github.com/anomalyco/blood/releases/download/v$BLOOD_VERSION/blood-$BLOOD_VERSION-linux-x86_64.tar.gz
BLOOD_SHA=1ed9c1a22f26a5de04901a0cd2ac4e5dc86fc74dc1151231d30cc01f88a1b9c8

say() { printf '%s\n' "$*"; }
stop() { printf 'install: %s\n' "$*" >&2; exit 1; }
has() { command -v "$1" > /dev/null 2>&1; }

# is_blood PATH: a compiler that starts and is the version this tool works with.
is_blood() {
  [ -x "$1" ] || return 1
  case "$("$1" --version 2> /dev/null)" in
    "blood $BLOOD_VERSION" | "blood $BLOOD_VERSION "*) return 0 ;;
  esac
  return 1
}

# checked FILE SHA256
checked() { printf '%s  %s\n' "$2" "$1" | sha256sum -c - > /dev/null 2>&1; }

# link NAME TARGET: never replaces a file that is not a link of ours.
link() {
  if [ -e "$bin/$1" ] || [ -L "$bin/$1" ]; then
    case "$(readlink "$bin/$1" 2> /dev/null)" in
      "$home"/*) rm -f "$bin/$1" ;;
      *) say "kept      $bin/$1, which is not from this script. Ours is $2"; return ;;
    esac
  fi
  ln -s "$2" "$bin/$1"
}

uninstall() {
  for name in blood-anything blood; do
    case "$(readlink "$bin/$name" 2> /dev/null)" in
      "$home"/*) rm -f "$bin/$name"; say "removed   $bin/$name" ;;
    esac
  done
  if [ -f "$home/$mark" ]; then
    rm -rf "$home"; say "removed   $home"
  else
    say "nothing of this script in $home"
  fi
  say "Your own projects, and a Blood that this script did not install, are untouched."
}

# The release, if there is one, else a build from the source on the main branch.
install_tool() {
  tool=$home/bin/blood-anything
  if [ "$(cat "$home/version" 2> /dev/null)" = "$VERSION" ] && [ -x "$tool" ]; then
    say "kept      blood-anything $VERSION"; return
  fi
  name=blood-anything-$VERSION-linux-x86_64
  code=$(curl -sSL -o "$temp/sums" -w '%{http_code}' "$RELEASES/v$VERSION/SHA256SUMS.txt") || stop "cannot reach $RELEASES. Try again later."
  mkdir -p "$home/bin"
  case $code in
    200)
      say "fetching  blood-anything $VERSION"
      curl -fsSL -o "$temp/$name.tar.gz" "$RELEASES/v$VERSION/$name.tar.gz" || stop "the download broke off. Nothing was changed; try again."
      sum=$(sed -n "s/^\([0-9a-f]\{64\}\)  $name\.tar\.gz\$/\1/p" "$temp/sums")
      [ -n "$sum" ] && checked "$temp/$name.tar.gz" "$sum" || stop "the SHA-256 of $name.tar.gz is not the one in SHA256SUMS.txt. Nothing was installed."
      tar xzf "$temp/$name.tar.gz" -C "$temp"
      built=$temp/$name/blood-anything; now=$VERSION
      ;;
    404)
      say "There is no release $VERSION yet, so this builds from the source. It takes a minute or two."
      has cargo || stop "building needs Rust 1.88 or newer. Get it from https://rustup.rs, open a new terminal and run this again."
      minor=$(cargo --version | sed -n 's/^cargo 1\.\([0-9]*\)\..*/\1/p')
      [ "${minor:-0}" -ge 88 ] || stop "building needs Rust 1.88 or newer, and this is $(cargo --version). Run: rustup update stable"
      has cc || stop "building needs a C compiler to link. On Debian and Ubuntu: sudo apt-get install -y clang lld"
      cargo install --quiet --locked --git "$REPO" --root "$home/cargo" blood-anything || stop "the build failed. The lines above say why."
      built=$home/cargo/bin/blood-anything; now=source
      ;;
    *) stop "$RELEASES answered with HTTP $code. Try again later." ;;
  esac
  cp "$built" "$tool.new"
  "$tool.new" help > /dev/null 2>&1 || { rm -f "$tool.new"; stop "the program does not start on this system. Nothing was changed."; }
  mv -f "$tool.new" "$tool"
  say "$now" > "$home/version"
  say "installed blood-anything ($now)"
}

# Sets `blood` to the compiler to use.
install_blood() {
  for blood in "${BLOOD:-}" "$(command -v blood 2> /dev/null || :)" "$home/blood-$BLOOD_VERSION/blood" "$HOME/blood-$BLOOD_VERSION/blood"; do
    if [ -n "$blood" ] && is_blood "$blood"; then say "kept      Blood $BLOOD_VERSION at $blood"; return; fi
  done
  say "fetching  Blood $BLOOD_VERSION, 120 MB"
  curl -fsSL -o "$temp/blood.tar.gz" "$BLOOD_URL" || stop "the download of Blood broke off. blood-anything is installed; run this again for the rest."
  checked "$temp/blood.tar.gz" "$BLOOD_SHA" || stop "the SHA-256 of the Blood archive is wrong. It was not installed."
  mkdir "$temp/blood"
  tar xzf "$temp/blood.tar.gz" -C "$temp/blood"
  is_blood "$temp/blood/blood" || stop "Blood does not start on this system. It was not installed."
  rm -rf "$home/blood-$BLOOD_VERSION"
  mv "$temp/blood" "$home/blood-$BLOOD_VERSION"
  blood=$home/blood-$BLOOD_VERSION/blood
  say "installed Blood $BLOOD_VERSION"
}

check_clang() {
  cc=${BLOOD_CC:-clang}
  major=$("$cc" --version 2> /dev/null | sed -n 's/.*clang version \([0-9]*\).*/\1/p' | sed -n 1p) || major=
  if [ "${major:-0}" -ge 16 ]; then say "kept      Clang $major"; return; fi
  say ""
  if [ -n "$major" ]; then say "CLANG IS TOO OLD: this is $major, and Blood needs 16 or newer."; else say "CLANG IS MISSING: Blood needs version 16 or newer to build and to run tests."; fi
  if has apt-get; then say "  sudo apt-get install -y clang lld"
  elif has dnf; then say "  sudo dnf install -y clang lld"
  elif has pacman; then say "  sudo pacman -S clang lld"
  else say "  Install clang and lld with your package manager."; fi
  say "This script does not do it, because it needs root. Is a newer one under another name? export BLOOD_CC=clang-18"
}

main() {
  [ "$(id -u)" != 0 ] || [ -n "${BLOOD_ANYTHING_HOME:-}" ] || say "You are root, so this installs for root only."
  home=${BLOOD_ANYTHING_HOME:-${HOME:?}/.local/share/blood-anything}
  bin=${BLOOD_ANYTHING_BIN:-$HOME/.local/bin}
  mark=installed-by-install.sh
  case "$home" in /?*) ;; *) stop "BLOOD_ANYTHING_HOME must be an absolute path." ;; esac
  case "$bin" in /?*) ;; *) stop "BLOOD_ANYTHING_BIN must be an absolute path." ;; esac
  case "${1:-install}" in
    install) ;;
    uninstall) uninstall; return ;;
    *) stop "unknown word \`$1\`. Use nothing, or uninstall." ;;
  esac

  [ "$(uname -s) $(uname -m)" = "Linux x86_64" ] || stop "this is $(uname -s) $(uname -m), and the script is for Linux x86_64. For Windows there is install.ps1."
  grep -qw avx2 /proc/cpuinfo && grep -qw bmi2 /proc/cpuinfo || stop "this processor has no AVX2 and BMI2, which code made by Blood needs."
  for tool in curl tar sha256sum; do has "$tool" || stop "\`$tool\` is missing."; done
  if [ -d "$home" ] && [ ! -f "$home/$mark" ] && [ -n "$(ls -A "$home")" ]; then
    stop "$home exists and is not from this script. Set BLOOD_ANYTHING_HOME to another folder."
  fi
  mkdir -p "$home" "$bin"
  say "Made by install.sh of $REPO. Remove it all with: install.sh uninstall" > "$home/$mark"
  temp=$(mktemp -d "$home/tmp.XXXXXX")
  trap 'rm -rf "$temp"' 0
  trap 'exit 1' HUP INT TERM

  install_tool
  install_blood
  link blood-anything "$home/bin/blood-anything"
  # `blood` on PATH stays what it is. Only when there is none, ours gets the name.
  onpath=$(command -v blood 2> /dev/null || :)
  case "$onpath" in "" | "$bin/blood") link blood "$blood" ;; esac
  check_clang

  say ""
  case ":$PATH:" in
    *":$bin:"*) ;;
    *) say "Not on PATH yet. For this terminal, and in ~/.profile or ~/.bashrc for later ones:"; say "  export PATH=\"$bin:\$PATH\"" ;;
  esac
  if [ -n "$onpath" ] && ! is_blood "$onpath"; then
    say "\`blood\` on your PATH is another version. blood-anything needs this one:"; say "  export BLOOD=\"$blood\""
  fi
  say "Check it:  blood-anything doctor"
  say "Remove it: sh install.sh uninstall"
}

# On the last line, so that a download that breaks off runs nothing.
main "$@"
