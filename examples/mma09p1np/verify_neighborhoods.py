#!/usr/bin/env python3
"""Audit the two empirical Chapter 9 PSID neighborhood regressions."""

import argparse
import csv
import hashlib
import math
from pathlib import Path
import subprocess
import sys

from verify_histogram import SOURCE_PINS

HERE = Path(__file__).resolve().parent
TABLES = {"psid_neighborhoods.csv": 177, "psid_kernel_regression.csv": 100}


def compare(path, reference, count):
  with path.open() as native, reference.open() as r:
    left, right = csv.DictReader(native), csv.DictReader(r)
    if left.fieldnames != right.fieldnames:
      raise ValueError(f"CSV schema differs in {path.name}")
    rows = list(zip(left, right, strict=True))
  if len(rows) != count:
    raise ValueError(f"wrong row count in {path.name}")
  largest = 0.0
  for index, (a, b) in enumerate(rows, 1):
    for field in a:
      if a[field] == b[field] == "":
        continue
      x, y = float(a[field]), float(b[field])
      if not math.isclose(x, y, rel_tol=1e-11, abs_tol=1e-12):
        raise ValueError(f"{path.name} row {index} field {field}: {x} versus {y}")
      largest = max(largest, abs(x - y))
  return largest


def main():
  parser = argparse.ArgumentParser(description=__doc__)
  parser.add_argument("tabdat", type=Path)
  parser.add_argument("author_dir", type=Path)
  parser.add_argument("output", type=Path)
  args = parser.parse_args()
  tabdat, author, output = [p.resolve() for p in (args.tabdat, args.author_dir, args.output)]
  for name, expected in SOURCE_PINS.items():
    if hashlib.sha256((author / name).read_bytes()).hexdigest() != expected:
      raise ValueError(f"unexpected author version of {name}")
  output.mkdir()
  source = author / "psidf3050.dat"
  subprocess.run([sys.executable, str(HERE / "prepare.py"), str(source), str(output / "psid.csv")],
    check=True)
  result = subprocess.run([str(tabdat), "--json", "-f", str(HERE / "neighborhoods.td")],
    cwd=output, capture_output=True, text=True)
  if result.returncode:
    raise RuntimeError(result.stderr or result.stdout)
  (output / "native.jsonl").write_text(result.stdout)
  reference = output / "reference"
  subprocess.run(["Rscript", str(HERE / "neighborhood_reference.R"), str(source), str(reference)],
    check=True)
  largest = max(compare(output / name, reference / name, count) for name, count in TABLES.items())
  with (output / "psid_neighborhoods.csv").open() as stream:
    if sum(bool(row["full_window_mean"]) for row in csv.DictReader(stream)) != 125:
      raise ValueError("expected 125 complete neighborhoods")
  print(f"PASS: 177 source rows, 125 full neighborhoods, 100 kernel evaluations; max R difference {largest:.3g}")


if __name__ == "__main__":
  main()
