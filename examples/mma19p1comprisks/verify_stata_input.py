#!/usr/bin/env python3
"""Compare direct Stata loading with the independently prepared Chapter 19 data."""

import argparse
import csv
import json
from pathlib import Path
import shutil
import subprocess

HERE = Path(__file__).resolve().parent
PREPARE = HERE.parent / "mma17p4duration" / "prepare.R"


def quoted_identifier(name):
  return '"' + name.replace('"', '""') + '"'


def main():
  parser = argparse.ArgumentParser(description=__doc__)
  parser.add_argument("tabdat", type=Path)
  parser.add_argument("source", type=Path, help="authors' ema1996.dta")
  parser.add_argument("output", type=Path)
  args = parser.parse_args()
  output = args.output.resolve()
  output.mkdir()
  subprocess.run(["Rscript", str(PREPARE), str(args.source.resolve()),
    str(output / "reference.csv")], check=True)
  reference_labels = output / "reference-labels.csv"
  subprocess.run(["Rscript", "-e",
    'a <- commandArgs(TRUE); x <- foreign::read.dta(a[1], convert.factors = FALSE); '
    'write.csv(data.frame(name = names(x), label = attr(x, "var.labels")), a[2], row.names = FALSE)',
    str(args.source.resolve()), str(reference_labels)], check=True)
  shutil.copyfile(args.source.resolve(), output / "source.dta")
  with (output / "reference.csv").open(newline="") as stream:
    reference = list(csv.DictReader(stream))
  columns = list(reference[0])[1:]
  projection = ", ".join(f"CAST({quoted_identifier(name)} AS DOUBLE) AS "
    f"{quoted_identifier(name)}" for name in columns)
  result = subprocess.run([str(args.tabdat.resolve()), "--json", "-c", "use source.dta",
    "-c", "label list", "-c", f'sql """SELECT {projection} FROM active""" into numeric_reference',
    "-c", "export native.csv"], cwd=output, capture_output=True, text=True, check=True)
  (output / "native.jsonl").write_text(result.stdout)
  with (output / "native.csv").open(newline="") as stream:
    native = list(csv.DictReader(stream))
  if len(reference) != 3343 or len(columns) != 43 or list(native[0]) != columns:
    raise ValueError("unexpected source or native layout")
  for index, (row, expected) in enumerate(zip(native, reference, strict=True), 1):
    if int(expected["source_row"]) != index:
      raise ValueError(f"reference source position differs at {index}")
    for name in columns:
      if float(row[name]) != float(expected[name]):
        raise ValueError(f"decoded value differs at source row {index}, column {name}")
  records = {entry["result_type"]: entry["data"] for entry in map(json.loads, result.stdout.splitlines())}
  labels = records["LabelResult"]["metadata"]["variable_labels"]
  with reference_labels.open(newline="") as stream:
    expected_labels = {row["name"]: row["label"] for row in csv.DictReader(stream)}
  if len(labels) != len(columns) or dict(labels) != expected_labels:
    raise ValueError("expected original Stata variable labels")
  print(f"PASS: {len(native) * len(columns)} exact numeric cells in source order "
    f"and {len(labels)} imported variable labels")


if __name__ == "__main__":
  main()
