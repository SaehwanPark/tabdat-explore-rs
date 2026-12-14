#!/bin/sh
# Stage beside the destination; publish only after a complete successful conversion.
set -eu
full_decade=no
wide=no
case "$#:${3-}" in
  2:) ;;
  3:--full-decade) full_decade=yes ;;
  3:--wide) wide=yes ;;
  *)
    echo "usage: sh prepare.sh patr7079.asc output.csv [--full-decade|--wide]" >&2
    exit 1
    ;;
esac
here=$(CDPATH= cd "$(dirname "$0")" && pwd)
case "$1" in /*) input=$1 ;; *) input="$(pwd)/$1" ;; esac
case "$2" in /*) output=$2 ;; *) output="$(pwd)/$2" ;; esac
if [ -e "$output" ] || [ -L "$output" ]; then
  echo "refusing existing output: $output" >&2
  exit 1
fi
tmp=$(mktemp "$output.tmp.XXXXXX")
trap 'rm -f "$tmp"' 0
trap 'exit 1' 1 2 15
awk -v wide="$wide" -v full_decade="$full_decade" -f "$here/patents_to_csv.awk" "$input" > "$tmp"
ln "$tmp" "$output"
