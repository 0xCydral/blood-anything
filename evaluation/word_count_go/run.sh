#!/bin/sh
set -e
cd "$(dirname "$0")"
mkdir -p .work
[ .work/original -nt main.go ] || { go build -o .work/original.$$ main.go && mv .work/original.$$ .work/original; }
exec .work/original
