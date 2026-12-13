"""Print one matching Markdown section or list candidate headings with line numbers."""

import argparse
from pathlib import Path
import re
import sys


def headings(lines):
  fence = None
  for index, line in enumerate(lines):
    if fence:
      if re.fullmatch(r" {0,3}" + fence + r"\s*", line):
        fence = None
      continue
    marker = re.match(r" {0,3}(`{3,}|~{3,})", line)
    if marker:
      fence = marker[1][0] + "{%d,}" % len(marker[1])
      continue
    heading = re.match(r" {0,3}(#{1,6})[ \t]+(.+)", line)
    if heading:
      yield index, len(heading[1]), heading[2].strip()


def section(lines, query):
  entries = list(headings(lines))
  matches = [entry for entry in entries if query.casefold() in entry[2].casefold()]
  exact = [entry for entry in matches if query.casefold() == entry[2].casefold()]
  matches = exact or matches
  if len(matches) != 1:
    for index, _, title in matches:
      print(f"{index + 1}: {title}", file=sys.stderr)
    raise SystemExit(f"{len(matches)} matching headings, expected one")
  start, level, _ = matches[0]
  end = next((i for i, depth, _ in entries if i > start and depth <= level), len(lines))
  return "".join(lines[start:end])


if __name__ == "__main__":
  parser = argparse.ArgumentParser(description=__doc__)
  parser.add_argument("file", type=Path)
  parser.add_argument("heading", help="case-insensitive literal substring")
  args = parser.parse_args()
  print(section(args.file.read_text(encoding="utf-8").splitlines(True), args.heading), end="")
