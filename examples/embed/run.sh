#!/bin/sh
# Builds the library, then calls it from C and from Python. Needs Blood ($BLOOD or `blood`), clang and python3.
set -e
cd "$(dirname "$0")"
B=${BLOOD:-blood}
"$B" check
"$B" test
"$B" build embed --emit cdylib --emit-header embed.h -o libembed.so
clang -O2 call.c -o call ./libembed.so
./call
python3 call.py
