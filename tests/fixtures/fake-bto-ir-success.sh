#!/bin/sh
set -eu

payload=$(tr -d '[:space:]')
case "$payload" in
  *'"format":"bto-ir-timings"'*'"frequency_hz":36700'*) ;;
  *) echo "invalid stdin" >&2; exit 9 ;;
esac
printf 'args:%s\n' "$*"
