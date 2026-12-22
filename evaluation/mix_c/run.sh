#!/bin/sh
set -e
cd "$(dirname "$0")"
mkdir -p .work
[ .work/original -nt original.c ] || { cc -O2 original.c -o .work/original.$$ && mv .work/original.$$ .work/original; }
exec .work/original
