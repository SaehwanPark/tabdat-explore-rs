#!/usr/bin/env python3
"""Verify Table 10.1 with high-precision arithmetic and the companion log."""

import argparse
import csv
from decimal import Decimal, localcontext
import hashlib
import math
from pathlib import Path
import re
import shutil
import subprocess

HERE = Path(__file__).resolve().parent
ARTIFACTS = ("rounds.csv", "diagnostics.csv")
ROUND_FIELDS = ("round_index", "estimate", "gradient", "weight", "objective")
DIAGNOSTICS = (
  "outcome_mean", "initial_estimate", "rounds", "analytic_estimate",
  "final_estimate", "estimate_error", "final_gradient", "objective_gap",
)
PINNED = {
  "mma10p1gradient.do": "1d30ff0ac52a4783a624f51b586eb073b93041406280c6872be88a14eaf42bd5",
  "mma10p1gradient.txt": "90af1f01197ece7c1c4435cca9cf049d8a76dfd1c1e8ea1633ec07715ca8cb51",
}


def decimal_reference(outcome_mean, initial_estimate):
  with localcontext() as context:
    context.prec = 80
    mean, start = Decimal(outcome_mean), Decimal(initial_estimate)
    estimate = start
    trace = []
    for index in range(1, 7):
      fitted = estimate.exp()
      gradient = fitted * (mean - fitted)
      weight = 1 / (fitted * fitted)
      objective = fitted * (mean - fitted / 2)
      trace.append((index, estimate, gradient, weight, objective))
      if index < 6:
        estimate += mean / fitted - 1
    optimum = mean.ln()
    gap = (mean - estimate.exp()) ** 2 / 2
    return trace, (mean, start, 6, optimum, estimate, estimate - optimum, trace[-1][2], gap)


def read_table(path, fields):
  with path.open(newline="") as stream:
    reader = csv.DictReader(stream)
    if reader.fieldnames != list(fields):
      raise ValueError(f"{path.name}: invalid columns")
    return [tuple(Decimal(row[field]) for field in fields) for row in reader]


def approximate(actual, expected, label, *, relative=1e-14, absolute=6e-16):
  if not math.isclose(float(actual), float(expected), rel_tol=relative, abs_tol=absolute):
    raise ValueError(f"{label}: {actual} differs from {expected}")


def author_trace(author):
  for name, digest in PINNED.items():
    if hashlib.sha256((author / name).read_bytes()).hexdigest() != digest:
      raise ValueError(f"{name}: author SHA-256 mismatch")
  log = (author / "mma10p1gradient.txt").read_text()
  historical = []
  for line in log.splitlines():
    match = re.fullmatch(r"\s*([1-6]):\s+(.+?)\s*", line)
    if match:
      historical.append((int(match[1]), *(Decimal(word) for word in match[2].split())))
  if [row[0] for row in historical] != list(range(1, 7)) or any(len(row) != 5 for row in historical):
    raise ValueError("author scoring trace is incomplete")
  return historical


def compare_artifacts(work, mean, start, historical=None):
  trace = read_table(work / "rounds.csv", ROUND_FIELDS)
  diagnostics = read_table(work / "diagnostics.csv", DIAGNOSTICS)
  expected_trace, expected_diagnostics = decimal_reference(mean, start)
  if len(trace) != 6 or len(diagnostics) != 1:
    raise ValueError("incorrect report row counts")
  max_error = Decimal(0)
  for actual, expected in zip(trace, expected_trace, strict=True):
    if actual[0] != expected[0]:
      raise ValueError("incorrect round order")
    for field, value, target in zip(ROUND_FIELDS[1:], actual[1:], expected[1:], strict=True):
      approximate(value, target, f"round {actual[0]} {field}")
      max_error = max(max_error, abs(value - target))
  for field, value, target in zip(DIAGNOSTICS, diagnostics[0], expected_diagnostics, strict=True):
    if field == "objective_gap":
      approximate(value, target, field, relative=0.003, absolute=0.0)
    else:
      approximate(value, target, field)
  if historical:
    for source, native in zip(historical, trace, strict=True):
      for observed, expected in zip(native[1:], source[1:], strict=True):
        displayed_half_unit = Decimal(5).scaleb(expected.as_tuple().exponent - 1)
        if abs(observed - expected) > displayed_half_unit:
          raise ValueError(f"round {source[0]} misses displayed author value {expected}")
    if not Decimal("-4e-13") < diagnostics[0][6] < Decimal("-2e-13"):
      raise ValueError("the final gradient lost its sign or scale")
  return max_error


def run(binary, directory, mode="--json"):
  return subprocess.run(
    [str(binary), mode, "-f", str(HERE / "scoring.td")],
    cwd=directory, capture_output=True, text=True,
  )


def prepare(root, name, body):
  directory = root / name
  directory.mkdir()
  (directory / "scoring_input.csv").write_text("outcome_mean,initial_estimate\n" + body)
  return directory


def controls(binary, work):
  invalid = (
    "", "0,0\n", "-1,0\n", "2,NaN\n", "foo,0\n", "2,0\n3,0\n",
    "2,800\n", "2,-800\n",
  )
  for index, body in enumerate(invalid):
    directory = prepare(work, f"invalid_{index}", body)
    if run(binary, directory).returncode == 0 or any((directory / name).exists() for name in ARTIFACTS):
      raise ValueError(f"invalid case {index} published output")
  for name, mean, start in (("stationary", "1", "0"), ("longer", "2", "20")):
    directory = prepare(work, name, f"{mean},{start}\n")
    run(binary, directory).check_returncode()
    compare_artifacts(directory, mean, start)
  longer = read_table(work / "longer" / "diagnostics.csv", DIAGNOSTICS)[0]
  if abs(longer[5]) < 1:
    raise ValueError("the six-round stop lost the remaining estimate error")
  occupied = prepare(work, "occupied", "2,0\n")
  sentinel = occupied / ARTIFACTS[0]
  sentinel.write_bytes(b"original\n")
  if run(binary, occupied).returncode == 0 or sentinel.read_bytes() != b"original\n":
    raise ValueError("occupied file was not preserved")
  if (occupied / ARTIFACTS[1]).exists():
    raise ValueError("script continued after output failure")


def main():
  parser = argparse.ArgumentParser(description=__doc__)
  parser.add_argument("binary", type=Path)
  parser.add_argument("author_directory", type=Path)
  parser.add_argument("fresh_output_directory", type=Path)
  args = parser.parse_args()
  binary = args.binary.resolve()
  historical = author_trace(args.author_directory)
  root = args.fresh_output_directory
  root.mkdir()
  for mode in ("json", "text"):
    directory = root / mode
    directory.mkdir()
    shutil.copyfile(HERE / "scoring_input.csv", directory / "scoring_input.csv")
    run(binary, directory, f"--{mode}").check_returncode()
  for name in ARTIFACTS:
    if (root / "json" / name).read_bytes() != (root / "text" / name).read_bytes():
      raise ValueError(f"{name} differs between JSON and text modes")
  max_error = compare_artifacts(root / "json", "2", "0", historical)
  controls(binary, root)
  print(f"PASS: six scoring rounds, all author displays, diagnostics and I/O controls. Max trace difference {max_error:.3E}.")


if __name__ == "__main__":
  main()
