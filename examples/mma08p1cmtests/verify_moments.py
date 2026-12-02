#!/usr/bin/env python3
"""Independently audit Chapter 8 Poisson conditional-moment tests."""

import argparse
import csv
import hashlib
import math
from pathlib import Path
import re
import subprocess


HERE = Path(__file__).resolve().parent
OBS = 200
AUTHOR_SHA256 = {
  "mma08p1cmtests.asc": "cc2f5bacbde6a8c7b77aa4d36732feb1c0bbd5d618dfb4f7727f880631ad0222",
  "mma08p1cmtests.do": "d6ed748a4a6c8662937384b9a2b69560986a695b86415c65772619811afbd42a",
  "mma08p1cmtests.txt": "82c3103166439f797bce8c172e43b4c3e33a958b1a8c2a3cab6c292828c1118a",
}
SOURCE_FIELDS = ("source_row", "y", "x2")
FIT_FIELDS = ("observations", "intercept", "slope", "log_likelihood", "score_intercept_sum", "score_slope_sum")
TEST_FIELDS = ("case", "df", "with_scores", "with_scores_p", "without_scores", "without_scores_p")
MOMENT_FIELDS = ("source_row", "mean", "score_intercept", "score_slope", "mean_x2_squared", "variance_mean", "variance_mean_x2", "variance_y", "variance_y_x2", "information_x2_squared", "cell0", "cell1", "cell2")
CELL_FIELDS = ("cell", "observed", "expected", "pearson_contribution")
PEARSON_FIELDS = ("corrected_statistic", "author_statistic", "author_p_value", "author_observed3", "author_expected3")
ARTIFACTS = ("source.csv", "fit.csv", "tests.csv", "moments.csv", "cells.csv", "pearson.csv")


def rows(path):
  with path.open(newline="") as stream:
    return list(csv.DictReader(stream))


def close(actual, expected, label, tolerance=3e-8):
  actual, expected = float(actual), float(expected)
  if not math.isfinite(actual) or not math.isfinite(expected) or abs(actual - expected) > tolerance * (1 + abs(expected)):
    raise ValueError(f"{label}: {actual!r} != {expected!r}")


def inverse(matrix):
  n = len(matrix); work = [list(row) + [float(i == j) for j in range(n)] for i, row in enumerate(matrix)]
  for column in range(n):
    pivot = max(range(column, n), key=lambda row: abs(work[row][column]))
    if abs(work[pivot][column]) < 1e-14:
      raise ValueError("singular moment design")
    work[column], work[pivot] = work[pivot], work[column]
    scale = work[column][column]; work[column] = [value / scale for value in work[column]]
    for row in range(n):
      if row != column:
        scale = work[row][column]
        work[row] = [a - scale * b for a, b in zip(work[row], work[column], strict=True)]
  return [row[n:] for row in work]


def quadratic(vector, matrix):
  return math.fsum(a * b for a, b in zip(vector, [math.fsum(x * y for x, y in zip(row, vector, strict=True)) for row in matrix], strict=True))


def chi2_p(value, df):
  value = max(0.0, value)
  if df == 1:
    return math.erfc(math.sqrt(value / 2))
  if df == 2:
    return math.exp(-value / 2)
  if df == 3:
    return math.erfc(math.sqrt(value / 2)) + math.sqrt(2 * value / math.pi) * math.exp(-value / 2)
  raise ValueError(df)


def source_audit(author):
  for name, digest in AUTHOR_SHA256.items():
    path = author / name
    if not path.is_file() or hashlib.sha256(path.read_bytes()).hexdigest() != digest:
      raise ValueError(f"{name}: author SHA-256 mismatch")
  program = (author / "mma08p1cmtests.do").read_text(errors="replace")
  for fact in ("set seed 10001", "set obs 200", "outfile y x2 using", "poisson y x2", "CMA", "CME"):
    if fact not in program:
      raise ValueError(f"author source fact missing: {fact}")
  source = []
  for line in (author / "mma08p1cmtests.asc").read_text().splitlines():
    if line.strip():
      y, x = line.split(); source.append((int(y), float(x)))
  if len(source) != OBS or any(y < 0 or not math.isfinite(x) for y, x in source):
    raise ValueError("author source changed")
  return source, (author / "mma08p1cmtests.txt").read_text(errors="replace")


def schema(path, fields):
  data = rows(path)
  if not data or tuple(data[0]) != fields:
    raise ValueError(f"{path.name}: schema changed")
  return data


def check_source(path, source):
  data = schema(path, SOURCE_FIELDS)
  if len(data) != OBS:
    raise ValueError("source row count changed")
  for index, (row, (y, x)) in enumerate(zip(data, source, strict=True), 1):
    if int(row["source_row"]) != index or int(row["y"]) != y or float(row["x2"]) != x:
      raise ValueError(f"source mismatch at row {index}")


def independent_values(root, source):
  fit = schema(root / "fit.csv", FIT_FIELDS)
  if len(fit) != 1 or int(fit[0]["observations"]) != OBS:
    raise ValueError("fit metadata changed")
  fit = fit[0]; intercept, slope = float(fit["intercept"]), float(fit["slope"])
  means = []
  moment_rows = []
  score_rows = []
  for index, (y, x) in enumerate(source, 1):
    mean = math.exp(intercept + slope * x); residual = y - mean
    p0, p1, p2 = math.exp(-mean), math.exp(-mean) * mean, math.exp(-mean) * mean * mean / 2
    moment_rows.append((index, mean, residual, residual * x, residual * x * x, residual * residual - mean, (residual * residual - mean) * x, residual * residual - y, (residual * residual - y) * x, (residual * residual - y) * x * x, (1 if y == 0 else 0) - p0, (1 if y == 1 else 0) - p1, (1 if y == 2 else 0) - p2))
    means.append(mean); score_rows.append((residual, residual * x))
  for field, value in (("score_intercept_sum", math.fsum(s[0] for s in score_rows)), ("score_slope_sum", math.fsum(s[1] for s in score_rows))):
    close(fit[field], value, field, 2e-6)
  return fit, means, moment_rows, score_rows


def check_moments(path, expected):
  data = schema(path, MOMENT_FIELDS)
  if len(data) != OBS:
    raise ValueError("moments row count changed")
  for index, (row, values) in enumerate(zip(data, expected, strict=True), 1):
    if int(row["source_row"]) != index:
      raise ValueError("moment source order changed")
    for field, value in zip(MOMENT_FIELDS[1:], values[1:], strict=True):
      close(row[field], value, f"moments row {index} {field}", 3e-7)


def check_cells(path, source, means):
  data = schema(path, CELL_FIELDS)
  if [row["cell"] for row in data] != ["0", "1", "2", "3plus"]:
    raise ValueError("cell order changed")
  observed = [sum(y == cell for y, _ in source) for cell in range(3)]
  observed.append(sum(y >= 3 for y, _ in source))
  expected = [sum(math.exp(-m) * m ** cell / math.factorial(cell) for m in means) for cell in range(3)]
  expected.append(OBS - sum(expected))
  for row, o, e in zip(data, observed, expected, strict=True):
    if int(row["observed"]) != o:
      raise ValueError(f"cell {row['cell']} observed count changed")
    close(row["expected"], e, f"cell {row['cell']} expected", 3e-7)
    close(row["pearson_contribution"], (o - e) ** 2 / e, f"cell {row['cell']} contribution", 3e-7)


def check_tests(path, source, means, scores):
  data = schema(path, TEST_FIELDS)
  if [row["case"] for row in data] != list("ABCDE"):
    raise ValueError("test case order changed")
  residual = [y - mean for (y, _), mean in zip(source, means, strict=True)]
  x = [value for _, value in source]
  moments = {
    "A": [(r * z * z,) for r, z in zip(residual, x, strict=True)],
    "B": [((r * r - m), (r * r - m) * z) for r, m, z in zip(residual, means, x, strict=True)],
    "C": [((r * r - y), (r * r - y) * z) for r, (y, z) in zip(residual, source, strict=True)],
    "D": [((r * r - y), (r * r - y) * z, (r * r - y) * z * z) for r, (y, z) in zip(residual, source, strict=True)],
    "E": [[(1 if y == cell else 0) - math.exp(-m) * m ** cell / math.factorial(cell) for cell in range(3)] for (y, _), m in zip(source, means, strict=True)],
  }
  dfs = {"A": 1, "B": 2, "C": 2, "D": 3, "E": 3}
  for row in data:
    case = row["case"]; m = moments[case]; score_design = [list(s) for s in scores]
    def stat(extra):
      design = [list(v) + (list(s) if extra else []) for v, s in zip(m, score_design, strict=True)]
      total = [math.fsum(v[j] for v in design) for j in range(len(design[0]))]
      cross = [[math.fsum(v[i] * v[j] for v in design) for j in range(len(design[0]))] for i in range(len(design[0]))]
      return quadratic(total, inverse(cross))
    with_scores, without_scores = stat(True), stat(False)
    if int(row["df"]) != dfs[case]:
      raise ValueError(f"test {case} df changed")
    for field, value in (("with_scores", with_scores), ("with_scores_p", chi2_p(with_scores, dfs[case])), ("without_scores", without_scores), ("without_scores_p", chi2_p(without_scores, dfs[case]))):
      close(row[field], value, f"test {case} {field}", 2e-6)


def check_pearson(path, source, means):
  data = schema(path, PEARSON_FIELDS)
  if len(data) != 1:
    raise ValueError("pearson row count changed")
  observed = [sum(y == cell for y, _ in source) for cell in range(3)] + [sum(y >= 3 for y, _ in source)]
  expected = [sum(math.exp(-m) * m ** cell / math.factorial(cell) for m in means) for cell in range(3)]
  expected.append(OBS - sum(expected))
  # Preserve the historical aggregation: the final cell is formed as 1
  # minus the first three totals.  The corrected four-cell statistic is
  # checked separately above.
  author_observed3 = 1 - sum(observed[:3])
  author_expected3 = 1 - sum(expected[:3])
  traditional = sum((o - e) ** 2 / e for o, e in zip(observed[:3], expected[:3], strict=True)) + (author_observed3 - author_expected3) ** 2 / author_expected3
  close(data[0]["corrected_statistic"], sum(float(row["pearson_contribution"]) for row in schema(path.parent / "cells.csv", CELL_FIELDS)), "corrected pearson", 2e-6)
  close(data[0]["author_statistic"], traditional, "author pearson", 2e-6)
  close(data[0]["author_observed3"], author_observed3, "author observed 3plus", 1e-8)
  close(data[0]["author_expected3"], author_expected3, "author expected 3plus", 2e-6)


def compare_reference(native, reference):
  for name, fields in (("source.csv", SOURCE_FIELDS), ("fit.csv", FIT_FIELDS), ("tests.csv", TEST_FIELDS), ("moments.csv", MOMENT_FIELDS), ("cells.csv", CELL_FIELDS), ("pearson.csv", PEARSON_FIELDS)):
    actual, expected = schema(native / name, fields), schema(reference / name, fields)
    if len(actual) != len(expected):
      raise ValueError(f"{name}: R count differs")
    for index, (a, e) in enumerate(zip(actual, expected, strict=True), 1):
      for field in fields:
        if field in ("case", "cell"):
          if a[field] != e[field]:
            raise ValueError(f"{name} row {index} {field} differs")
        elif field in ("source_row", "observations", "df"):
          if int(a[field]) != int(e[field]):
            raise ValueError(f"{name} row {index} {field} differs")
        else:
          close(a[field], e[field], f"{name} row {index} {field}", 3e-7)


def historical(log, tests):
  expected = {}
  no_score = {}
  for case in "ABCDE":
    match = re.findall(rf"^\s*CM{case}:\s+([-.\d]+)\s+p-value:\s+([-.\d]+)\s*$", log, re.MULTILINE)
    if not match:
      raise ValueError(f"historical CM{case} missing")
    expected[case] = tuple(float(v) for v in match[-1])
    match = re.findall(rf"^\s*CM{case} without scores:\s*([-\.\d]+)\s+with p =\s+([-\.\d]+)\s*$", log, re.MULTILINE)
    if not match:
      raise ValueError(f"historical CM{case} without-scores result missing")
    no_score[case] = tuple(float(v) for v in match[-1])
  diffs = []
  for row in tests:
    case = row["case"]
    for fields, target in ((("with_scores", "with_scores_p"), expected[case]), (("without_scores", "without_scores_p"), no_score[case])):
      diffs.extend(abs(float(row[field]) - value) for field, value in zip(fields, target, strict=True))
  discrepancy = max(diffs)
  if discrepancy > 4e-6:
    raise ValueError(f"historical display discrepancy too large: {discrepancy}")
  return expected, discrepancy


def controls(binary, author, root):
  occupied = root / "occupied"; occupied.mkdir(); sentinel = occupied / "sentinel.txt"; sentinel.write_text("preserve\n")
  result = subprocess.run([str(binary), str(author / "mma08p1cmtests.asc"), str(occupied)], capture_output=True, text=True)
  if result.returncode == 0 or "already exists" not in result.stdout + result.stderr or sentinel.read_text() != "preserve\n":
    raise ValueError("occupied output was not preserved")
  if any((occupied / name).exists() for name in ARTIFACTS):
    raise ValueError("occupied output received artifacts")
  malformed = root / "malformed.asc"; malformed.write_text("1 0\nnot numeric\n")
  invalid = root / "invalid"
  result = subprocess.run([str(binary), str(malformed), str(invalid)], capture_output=True, text=True)
  if result.returncode == 0 or invalid.exists():
    raise ValueError("malformed source published output")


def replay(binary, author, root):
  first, second = root / "replay_a", root / "replay_b"
  for output in (first, second):
    result = subprocess.run([str(binary), str(author / "mma08p1cmtests.asc"), str(output)], capture_output=True, text=True)
    if result.returncode != 0:
      raise ValueError(f"replay failed: {result.stderr}")
  for name in ARTIFACTS:
    if (first / name).read_bytes() != (second / name).read_bytes():
      raise ValueError(f"replay {name} is not byte-identical")


def main():
  parser = argparse.ArgumentParser(description=__doc__)
  parser.add_argument("binary", type=Path); parser.add_argument("author_directory", type=Path); parser.add_argument("fresh_output_directory", type=Path)
  args = parser.parse_args(); binary, author, output = args.binary.resolve(), args.author_directory.resolve(), args.fresh_output_directory.resolve()
  if output.exists():
    raise ValueError(f"fresh output exists: {output}")
  source, log = source_audit(author)
  result = subprocess.run([str(binary), str(author / "mma08p1cmtests.asc"), str(output)], capture_output=True, text=True)
  if result.returncode != 0:
    raise RuntimeError(result.stderr or result.stdout)
  check_source(output / "source.csv", source)
  fit, means, moment_rows, scores = independent_values(output, source)
  check_moments(output / "moments.csv", moment_rows)
  check_cells(output / "cells.csv", source, means)
  check_tests(output / "tests.csv", source, means, scores)
  check_pearson(output / "pearson.csv", source, means)
  reference = output / "reference"
  subprocess.run(["Rscript", str(HERE / "reference.R"), str(author / "mma08p1cmtests.asc"), str(reference)], check=True)
  compare_reference(output, reference)
  tests = schema(output / "tests.csv", TEST_FIELDS); _, discrepancy = historical(log, tests)
  controls(binary, author, output); replay(binary, author, output)
  print(f"PASS: 200 exact source rows, Poisson scores/moments/cells, A-E score and no-score tests, Pearson correction, R comparison, replay and failure guards; max historical display discrepancy {discrepancy:.3g}")


if __name__ == "__main__":
  main()
