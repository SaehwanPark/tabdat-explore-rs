#!/usr/bin/env python3
"""Compare the Figure 9.4 native kernel curves with base R and the author log."""

import argparse
import csv
import hashlib
import math
from pathlib import Path
import re
import subprocess
import sys
import xml.etree.ElementTree as ET

from verify_histogram import SOURCE_PINS


HERE = Path(__file__).resolve().parent
KERNELS = ("epanechnikov", "gaussian", "biweight", "rectangular")
COLUMNS = ("grid_index", "log_wage_grid", *(f"bandwidth_{k}" for k in KERNELS),
  *(f"density_{k}" for k in KERNELS))


def close(a, b):
  return math.isclose(float(a), float(b), rel_tol=1e-11, abs_tol=1e-12)


def read_curves(path):
  with path.open() as stream:
    rows = csv.DictReader(stream)
    if tuple(rows.fieldnames or ()) != COLUMNS:
      raise ValueError(f"unexpected columns in {path}")
    return list(rows)


def verify_svg(path, rows):
  root = ET.parse(path).getroot()
  lines = [node for node in root.iter() if node.get("class") == "line-series"]
  names = [f"density_{name}" for name in KERNELS[1:]]
  if [node.get("data-variable") for node in lines] != names:
    raise ValueError("incorrect SVG line series")
  for line, field in zip(lines, names, strict=True):
    values = line.attrib["data-y-values"].split(",")
    positions = line.attrib["data-x-values"].split(",")
    if line.attrib["d"].count("M") != 1 or line.attrib["d"].count("L") != len(rows) - 1:
      raise ValueError(f"incorrect SVG vertex count for {field}")
    for x, y, row in zip(positions, values, rows, strict=True):
      if not close(x, row["log_wage_grid"]) or not close(y, row[field]):
        raise ValueError(f"SVG values changed for {field}")
  marks = [node for node in root.iter() if node.get("class") == "scatter-point"]
  for mark, row in zip(marks, rows, strict=True):
    if not close(mark.attrib["data-x"], row["log_wage_grid"]) or not close(
      mark.attrib["data-y"], row["density_epanechnikov"]
    ):
      raise ValueError("incorrect Epanechnikov SVG evaluation")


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
  script = str(HERE / "kernels.td")
  result = subprocess.run([str(tabdat), "--json", "-f", script], cwd=output,
    capture_output=True, text=True)
  if result.returncode:
    raise RuntimeError(result.stderr or result.stdout)
  (output / "native.jsonl").write_text(result.stdout)
  reference = output / "reference.csv"
  subprocess.run(["Rscript", str(HERE / "kernel_reference.R"), str(source), str(reference)], check=True)
  native, expected = map(read_curves, (output / "psid_kernels.csv", reference))
  if len(native) != 512:
    raise ValueError("the grid must contain 512 points")
  differences = []
  for index, (row, ref) in enumerate(zip(native, expected, strict=True)):
    if int(row["grid_index"]) != index or int(ref["grid_index"]) != index:
      raise ValueError("unexpected grid order")
    for column in COLUMNS[1:]:
      if not close(row[column], ref[column]):
        raise ValueError(f"R disagreement in row {index}, {column}")
      differences.append(abs(float(row[column]) - float(ref[column])))
  verify_svg(output / "psid_kernels.svg", native)
  log = (author / "mma09p1np.txt").read_text(encoding="latin-1")
  labels = ("Usual Epanechnikov (epan2)", "Gaussian", "Quartic or biweight", "Uniform or rectangular")
  for name, label in zip(KERNELS, labels, strict=True):
    match = re.search(rf"^{re.escape(label)}:\s+(\.\d+)\s*$", log, re.MULTILINE)
    if not match or abs(float(match[1]) - float(native[0][f"bandwidth_{name}"])) > 4e-8:
      raise ValueError(f"historical bandwidth disagrees for {name}")
  print(f"PASS: 2,048 density values, four author widths and SVG series; max R difference {max(differences):.3g}")


if __name__ == "__main__":
  main()
