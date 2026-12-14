"""Check the MMA illustration register against the 2005 publisher's page index."""

import argparse
from collections import Counter
import hashlib
from pathlib import Path
import re
import sys

REGISTER = Path(__file__).resolve().parents[1] / "docs/reference/mma-illustrations.md"
# SHA-256 over sorted "F3.1 50\n", "T1.1 11\n", etc. Recompute from
# Cambridge front matter pp. xv–xix with --publisher (pdftotext -layout).
INDEX_SHA256 = "932d843f34287e5d9fc92d11ea465ea4ad20337844986b7cee01bc4a0e443ef4"
STATUSES = ("Validated", "In progress", "Planned", "Blocked", "Context")
ROW = re.compile(r"^\| (Figure|Table) ((?:[0-9]+|A|B)\.\d+) \| (\d+) \| ([^|]+) \| ([^|]+) \|$")


def check_pages(pages):
  canonical = "".join(f"{k} {pages[k]}\n" for k in sorted(pages))
  if hashlib.sha256(canonical.encode()).hexdigest() != INDEX_SHA256:
    raise ValueError("figure/table identifiers or page numbers differ from the 2005 lists")


def publisher_pages(text):
  lists = re.split(r"(?m)^[ \t]+List of (?:Figures|Tables)[ \t]*$", text)
  if len(lists) != 3:
    raise ValueError("expected both lists from pdftotext -layout on the front matter")
  pages = {}
  for prefix, part in zip("FT", lists[1:]):
    for line in part.splitlines():
      match = re.fullmatch(r"\s*((?:[0-9]+|A|B)\.\d+)\s+.+?\s+(\d+)\s*", line)
      if match:
        key = prefix + match[1]
        if key in pages:
          raise ValueError(f"duplicate publisher identifier {key}")
        pages[key] = int(match[2])
        if key == "TB.4":
          break
  check_pages(pages)
  return pages


def read_register(path):
  entries = {}
  pages = {}
  for line_no, line in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
    if not line.startswith("|") or line.startswith(("| Locator |", "| --- |")):
      continue
    match = ROW.fullmatch(line)
    if not match:
      raise ValueError(f"malformed row on line {line_no}")
    kind, number, page, status, description = match.groups()
    key = kind[0] + number
    if key in entries:
      raise ValueError(f"duplicate {key}")
    if status not in STATUSES or not description.strip():
      raise ValueError(f"invalid status or missing description for {key}")
    links = re.findall(r"\]\(([^)]+)\)", description)
    if status in ("Validated", "In progress") and not links:
      raise ValueError(f"{key} needs an evidence link")
    for target in links:
      if not (path.parent / target).is_file():
        raise ValueError(f"broken local link for {key}: {target}")
    entries[key] = (status, description)
    pages[key] = int(page)
  check_pages(pages)
  return entries


def main():
  parser = argparse.ArgumentParser(description=__doc__)
  parser.add_argument("--publisher", type=Path, help="layout text extracted from the publisher PDF")
  parser.add_argument("--open", action="store_true", help="list unresolved numerical illustrations")
  parser.add_argument("--chapter", choices=[str(i) for i in range(1, 28)] + ["A", "B"],
                      help="list entries from one chapter or appendix")
  args = parser.parse_args()
  if args.publisher:
    publisher_pages(args.publisher.read_text(encoding="utf-8"))
  entries = read_register(REGISTER)
  summary = Counter()
  for key, (status, name) in entries.items():
    if args.chapter and key[1:].split(".")[0] != args.chapter:
      continue
    if args.open and status in ("Context", "Validated"):
      continue
    if args.open or args.chapter:
      print(f"{key}  {status}  {name}")
    summary[status] += 1
  print(f"{sum(summary.values())} entries. " + ", ".join(f"{s} {summary[s]}" for s in STATUSES))


if __name__ == "__main__":
  try:
    main()
  except (OSError, ValueError) as error:
    sys.exit(str(error))
