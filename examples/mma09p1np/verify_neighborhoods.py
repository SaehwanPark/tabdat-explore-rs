#!/usr/bin/env python3
"""Audit the two empirical Chapter 9 PSID neighborhood regressions."""

import argparse
import csv
import hashlib
import math
from pathlib import Path
import shutil
import subprocess
import sys
import xml.etree.ElementTree as ET

from verify_histogram import SOURCE_PINS

HERE = Path(__file__).resolve().parent
TABLES = {"psid_neighborhoods.csv": 177, "psid_kernel_regression.csv": 100}
FIGURES = {
  "psid_neighborhoods.svg": ("psid_neighborhoods.csv", "educatn", "lnhwage",
    ("running_mean", "lowess_30")),
  "psid_kernel_regression.svg": ("psid_kernel_regression.csv", "education_grid", "local_mean",
    ("local_mean",)),
}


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


def check_figure(directory, figure, spec):
  table, x_name, outcome, line_names = spec
  with (directory / table).open() as stream:
    rows = list(csv.DictReader(stream))
  root = ET.parse(directory / figure).getroot()
  marks = [mark for mark in root.iter() if mark.get("class") == "scatter-point"]
  for index, (mark, row) in enumerate(zip(marks, rows, strict=True)):
    if (int(mark.attrib["data-row-index"]) != index
        or float(mark.attrib["data-x"]) != float(row[x_name])
        or float(mark.attrib["data-y"]) != float(row[outcome])):
      raise ValueError(f"{figure}: point {index} differs from the CSV")
  order = sorted(rows, key=lambda row: float(row[x_name]))
  lines = [line for line in root.iter() if line.get("class") == "line-series"]
  if tuple(line.get("data-variable") for line in lines) != line_names:
    raise ValueError(f"{figure}: unexpected line series")
  for line, name in zip(lines, line_names, strict=True):
    path = line.attrib["d"]
    if path.count("M") != 1 or path.count("L") != len(rows) - 1:
      raise ValueError(f"{figure}: incomplete path for {name}")
    for x, y, row in zip(line.attrib["data-x-values"].split(","),
        line.attrib["data-y-values"].split(","), order, strict=True):
      if float(x) != float(row[x_name]) or float(y) != float(row[name]):
        raise ValueError(f"{figure}: line values differ for {name}")


def run_script(tabdat, mode, directory):
  return subprocess.run([str(tabdat), mode, "-f", str(HERE / "neighborhoods.td")],
    cwd=directory, capture_output=True, text=True)


def replay(tabdat, output):
  text = output / "text-replay"
  text.mkdir()
  shutil.copyfile(output / "psid.csv", text / "psid.csv")
  result = run_script(tabdat, "--text", text)
  if result.returncode:
    raise RuntimeError(result.stderr or result.stdout)
  artifacts = tuple(TABLES) + tuple(FIGURES)
  for name in artifacts:
    if (text / name).read_bytes() != (output / name).read_bytes():
      raise ValueError(f"{name}: text and JSON replay differ")

  occupied = output / "occupied"
  occupied.mkdir()
  shutil.copyfile(output / "psid.csv", occupied / "psid.csv")
  sentinel = occupied / artifacts[0]
  sentinel.write_text("preserve\n")
  result = run_script(tabdat, "--text", occupied)
  if (result.returncode == 0 or "export target already exists" not in result.stderr
      or sentinel.read_text() != "preserve\n"
      or any((occupied / name).exists() for name in artifacts[1:])):
    raise ValueError("occupied first export was not preserved cleanly")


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
  result = run_script(tabdat, "--json", output)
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
  for figure, spec in FIGURES.items():
    check_figure(output, figure, spec)
  replay(tabdat, output)
  print(f"PASS: 177 source rows, 125 full neighborhoods, 100 kernel evaluations; max R difference {largest:.3g}")


if __name__ == "__main__":
  main()
