"""Convert the two author-supplied Chapter 4 ASCII files in source order."""
import argparse
import csv
import hashlib
import math
from pathlib import Path


SOURCES = {
  "weighted": ("mma04p1wls.asc", "y x e u", 100,
               "182c08bdc7314cd3e6c6a9dcb2877841e28bcb41691b3bc32e77200afa32b451"),
  "iv": ("mma04p3iv.asc", "y x z u v", 10000,
         "e857d8c38575fa405b385ba648158f76482e6d5b0d1dc226045e649658b7cb59"),
}


def prepare(source, kind):
  file, columns, count, digest = SOURCES[kind]
  raw = (source / file).read_bytes()
  if hashlib.sha256(raw).hexdigest() != digest:
    raise ValueError(f"{file}: expected the original author ASCII file")
  rows = [line.split() for line in raw.decode("ascii").splitlines()]
  names = columns.split()
  if len(rows) != count or any(len(row) != len(names) or
                               not all(math.isfinite(float(x)) for x in row) for row in rows):
    raise ValueError(f"{file}: wrong shape or nonfinite value")
  with Path(f"{kind}.csv").open("x", newline="", encoding="ascii") as output:
    writer = csv.writer(output, lineterminator="\n")
    writer.writerow(["id", *names])
    for i, row in enumerate(rows, 1):
      writer.writerow([i, *row])


if __name__ == "__main__":
  parser = argparse.ArgumentParser(description=__doc__)
  parser.add_argument("source", type=Path)
  parser.add_argument("kind", choices=SOURCES)
  args = parser.parse_args()
  prepare(args.source, args.kind)
