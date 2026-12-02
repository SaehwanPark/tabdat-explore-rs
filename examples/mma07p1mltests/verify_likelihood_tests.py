#!/usr/bin/env python3
"""Independently audit the Chapter 7 Poisson likelihood tests."""

import argparse
import csv
import hashlib
import math
from pathlib import Path
import re
import subprocess


HERE = Path(__file__).resolve().parent
AUTHOR_SHA256 = {
  "mma07p1mltests.asc": "20ed6ce5a24b957316509c9e84d57272235c84e930da8e43eae39087d02107fb",
  "mma07p1mltests.do": "b0a21a445c514b0db4db3ab8b5c971df2d8b89553a885b6367942ebd15072fb8",
  "mma07p1mltests.txt": "66aea8bd8816104306c11aecfb8cbc2469074f3d53f2a0a68d56120efff979fb",
}
SOURCE_FIELDS = ("source_row", "y", "x2", "x3", "x4")
FIT_FIELDS = ("model", "observations", "log_likelihood", "intercept", "b2", "b3", "b4")
TEST_FIELDS = ("case", "df", "wald", "wald_p", "likelihood_ratio", "likelihood_ratio_p", "score_information", "score_information_p", "score_opg", "score_opg_p")
RESTRICTED_FIELDS = ("case", "source_row", "mean", "score_intercept", "score_x2", "score_x3", "score_x4")
COVARIANCE_FIELDS = ("parameter", "intercept", "x2", "x3", "x4")
ARTIFACTS = ("source.csv", "fits.csv", "tests.csv", "restricted_rows.csv", "covariance.csv")


def rows(path):
  with path.open(newline="") as stream:
    return list(csv.DictReader(stream))


def close(actual, expected, label, tolerance=3e-8):
  actual, expected = float(actual), float(expected)
  if not math.isfinite(actual) or not math.isfinite(expected) or abs(actual - expected) > tolerance * (1 + abs(expected)):
    raise ValueError(f"{label}: {actual!r} != {expected!r}")


def inverse(matrix):
  n = len(matrix)
  work = [list(row) + [float(i == j) for j in range(n)] for i, row in enumerate(matrix)]
  for column in range(n):
    pivot = max(range(column, n), key=lambda row: abs(work[row][column]))
    if abs(work[pivot][column]) <= 1e-14:
      raise ValueError("singular independent information matrix")
    work[column], work[pivot] = work[pivot], work[column]
    scale = work[column][column]
    work[column] = [value / scale for value in work[column]]
    for row in range(n):
      if row == column:
        continue
      scale = work[row][column]
      work[row] = [a - scale * b for a, b in zip(work[row], work[column], strict=True)]
  return [row[n:] for row in work]


def matvec(matrix, vector):
  return [math.fsum(a * b for a, b in zip(row, vector, strict=True)) for row in matrix]


def quadratic(vector, matrix):
  return math.fsum(a * b for a, b in zip(vector, matvec(matrix, vector), strict=True))


def chi2_p(value, df):
  if df == 1:
    return math.erfc(math.sqrt(max(0.0, value) / 2.0))
  if df == 2:
    return math.exp(-max(0.0, value) / 2.0)
  raise ValueError(f"unsupported chi-square df {df}")


def source_audit(author):
  for name, digest in AUTHOR_SHA256.items():
    path = author / name
    if not path.is_file() or hashlib.sha256(path.read_bytes()).hexdigest() != digest:
      raise ValueError(f"{name}: author SHA-256 mismatch")
  program = (author / "mma07p1mltests.do").read_text(errors="replace")
  for fact in ("set seed 10001", "set obs 200", "outfile y x2 x3 x4", "poisson y x2 x3 x4", "LMdirect", "LMaux"):
    if fact not in program:
      raise ValueError(f"author source fact missing: {fact}")
  source = []
  for line in (author / "mma07p1mltests.asc").read_text().splitlines():
    if line.strip():
      values = line.split()
      if len(values) != 4:
        raise ValueError("author ASC source schema changed")
      source.append(tuple(float(value) for value in values))
  if len(source) != 200 or any(not math.isfinite(value) for row in source for value in row):
    raise ValueError("author source sample changed")
  return source, (author / "mma07p1mltests.txt").read_text(errors="replace")


def schema(path, fields):
  data = rows(path)
  if not data or tuple(data[0]) != fields:
    raise ValueError(f"{path.name}: schema changed")
  return data


def check_source(path, source):
  data = schema(path, SOURCE_FIELDS)
  if len(data) != len(source):
    raise ValueError("source row count changed")
  for index, (row, expected) in enumerate(zip(data, source, strict=True), 1):
    if int(row["source_row"]) != index:
      raise ValueError("source row order changed")
    for field, value in zip(SOURCE_FIELDS[1:], expected, strict=True):
      if float(row[field]) != value:
        raise ValueError(f"source value changed at row {index} {field}")


def fit_map(path):
  data = schema(path, FIT_FIELDS)
  if [row["model"] for row in data] != ["full", "A", "B", "C"] or len(data) != 4:
    raise ValueError("fit model order changed")
  for row in data:
    if int(row["observations"]) != 200 or any(not math.isfinite(float(row[field])) for field in FIT_FIELDS[2:]):
      raise ValueError(f"fit {row['model']} contains invalid values")
  return {row["model"]: row for row in data}


def check_covariance(path, source, full):
  data = schema(path, COVARIANCE_FIELDS)
  names = ["intercept", "x2", "x3", "x4"]
  if [row["parameter"] for row in data] != names or len(data) != 4:
    raise ValueError("covariance parameter order changed")
  beta = [float(full[name]) for name in ("intercept", "b2", "b3", "b4")]
  information = [[0.0] * 4 for _ in range(4)]
  for y, x2, x3, x4 in source:
    eta = math.fsum(v * b for v, b in zip((1.0, x2, x3, x4), beta, strict=True))
    mean = math.exp(eta)
    design = (1.0, x2, x3, x4)
    for i in range(4):
      for j in range(4):
        information[i][j] += mean * design[i] * design[j]
  expected = inverse(information)
  for i, row in enumerate(data):
    for j, field in enumerate(COVARIANCE_FIELDS[1:]):
      close(row[field], expected[i][j], f"covariance {i},{j}", 3e-8)
  return expected


def restricted_checks(path, source, fits):
  data = schema(path, RESTRICTED_FIELDS)
  if len(data) != 600 or [data[i * 200]["case"] for i in range(3)] != ["A", "B", "C"]:
    raise ValueError("restricted row order changed")
  for index, row in enumerate(data):
    case = ("A", "B", "C")[index // 200]
    source_row = index % 200 + 1
    if row["case"] != case or int(row["source_row"]) != source_row:
      raise ValueError("restricted source order changed")
    fit = fits[case]
    y, x2, x3, x4 = source[index % 200]
    beta = [float(fit[name]) for name in ("intercept", "b2", "b3", "b4")]
    mean = math.exp(math.fsum(v * b for v, b in zip((1.0, x2, x3, x4), beta, strict=True)))
    residual = y - mean
    for field, value in zip(RESTRICTED_FIELDS[2:], (mean, residual, residual * x2, residual * x3, residual * x4), strict=True):
      close(row[field], value, f"restricted {case} row {source_row} {field}", 3e-8)


def test_checks(path, source, fits, covariance):
  data = schema(path, TEST_FIELDS)
  if [row["case"] for row in data] != ["A", "B", "C", "D"] or len(data) != 4:
    raise ValueError("test case order changed")
  full = fits["full"]
  beta = [float(full[name]) for name in ("intercept", "b2", "b3", "b4")]
  matrix = covariance
  restrictions = {
    "A": ([beta[2]], [[matrix[2][2]]], 1),
    "B": ([beta[2], beta[3]], [[matrix[2][2], matrix[2][3]], [matrix[3][2], matrix[3][3]]], 2),
    "C": ([beta[2] - beta[3]], [[matrix[2][2] + matrix[3][3] - 2 * matrix[2][3]]], 1),
    "D": ([beta[2] / beta[3] - 1], [[matrix[2][2] / beta[3] ** 2 + beta[2] ** 2 * matrix[3][3] / beta[3] ** 4 - 2 * beta[2] * matrix[2][3] / beta[3] ** 3]], 1),
  }
  expected = {}
  for case, (h, variance, df) in restrictions.items():
    wald = quadratic(h, inverse(variance))
    expected[case] = {"df": df, "wald": wald, "wald_p": chi2_p(wald, df)}
  for case, restricted in (("A", fits["A"]), ("B", fits["B"]), ("C", fits["C"])):
    llr = 2 * (float(full["log_likelihood"]) - float(restricted["log_likelihood"]))
    expected[case].update(likelihood_ratio=llr, likelihood_ratio_p=chi2_p(llr, expected[case]["df"]))
    means = []
    scores = []
    for y, x2, x3, x4 in source:
      values = (1.0, x2, x3, x4)
      eta = math.fsum(v * float(restricted[name]) for v, name in zip(values, ("intercept", "b2", "b3", "b4"), strict=True))
      mean = math.exp(eta)
      means.append(mean)
      scores.append(tuple((y - mean) * value for value in values))
    total = [math.fsum(row[j] for row in scores) for j in range(4)]
    information = [[math.fsum(mean * row[i] * row[j] for mean, row in zip(means, ((1.0, x2, x3, x4) for _, x2, x3, x4 in source))) for j in range(4)] for i in range(4)]
    score_information = quadratic(total, inverse(information))
    opg = [[math.fsum(row[i] * row[j] for row in scores) for j in range(4)] for i in range(4)]
    score_opg = quadratic(total, inverse(opg))
    expected[case].update(score_information=score_information, score_information_p=chi2_p(score_information, expected[case]["df"]), score_opg=score_opg, score_opg_p=chi2_p(score_opg, expected[case]["df"]))
  expected["D"].update(likelihood_ratio=expected["C"]["likelihood_ratio"], likelihood_ratio_p=expected["C"]["likelihood_ratio_p"], score_information=expected["C"]["score_information"], score_information_p=expected["C"]["score_information_p"], score_opg=expected["C"]["score_opg"], score_opg_p=expected["C"]["score_opg_p"])
  for row in data:
    case = row["case"]
    if int(row["df"]) != expected[case]["df"]:
      raise ValueError(f"test {case} df changed")
    for field in TEST_FIELDS[2:]:
      close(row[field], expected[case][field], f"test {case} {field}", 4e-7)


def compare_reference(native, reference):
  fields = (("source.csv", SOURCE_FIELDS), ("fits.csv", FIT_FIELDS), ("tests.csv", TEST_FIELDS), ("restricted_rows.csv", RESTRICTED_FIELDS), ("covariance.csv", COVARIANCE_FIELDS))
  for name, expected_fields in fields:
    actual, expected = schema(native / name, expected_fields), schema(reference / name, expected_fields)
    if len(actual) != len(expected):
      raise ValueError(f"{name}: row count differs from R")
    for index, (a, e) in enumerate(zip(actual, expected), 1):
      for field in expected_fields:
        if field in ("model", "case", "parameter"):
          if a[field] != e[field]:
            raise ValueError(f"{name} row {index} {field} differs from R")
        elif field in ("source_row", "observations", "df"):
          if int(a[field]) != int(e[field]):
            raise ValueError(f"{name} row {index} {field} differs from R")
        else:
          close(a[field], e[field], f"{name} row {index} {field}")


def invoke(binary, source, output):
  return subprocess.run([str(binary), str(source), str(output)], capture_output=True, text=True)


def controls(binary, author, root):
  occupied = root / "occupied"
  occupied.mkdir()
  sentinel = occupied / "sentinel.txt"
  sentinel.write_text("preserve\n")
  result = invoke(binary, author / "mma07p1mltests.asc", occupied)
  if result.returncode == 0 or "already exists" not in result.stdout + result.stderr or sentinel.read_text() != "preserve\n":
    raise ValueError("occupied output directory was not preserved")
  if any((occupied / name).exists() for name in ARTIFACTS):
    raise ValueError("occupied output directory received artifacts")
  malformed = root / "malformed.asc"
  malformed.write_text("1 0 0 0\nnot numeric\n")
  invalid = root / "invalid"
  result = invoke(binary, malformed, invalid)
  if result.returncode == 0 or invalid.exists():
    raise ValueError("malformed source published output")


def replay(binary, author, root):
  first, second = root / "replay_a", root / "replay_b"
  for output in (first, second):
    result = invoke(binary, author / "mma07p1mltests.asc", output)
    if result.returncode != 0:
      raise ValueError(f"deterministic replay failed: {result.stderr}")
  for name in ARTIFACTS:
    if (first / name).read_bytes() != (second / name).read_bytes():
      raise ValueError(f"replay {name} is not byte-identical")


def author_extract(log, tests):
  methods = ("Wald", "LR", "LMdirect", "LMaux")
  extracted = {}
  for method in methods:
    for case in "ABC":
      match = re.search(rf"^\s*{method}{case}\s+([-.\d]+)\s+p-value\s+([-.\d]+)\s*$", log, re.MULTILINE)
      if not match:
        raise ValueError(f"historical {method}{case} missing")
      extracted[(method, case)] = tuple(float(value) for value in match.groups())
    if method == "Wald":
      match = re.search(r"^\s*WaldD\s+([-.\d]+)\s+p-value\s+([-.\d]+)\s*$", log, re.MULTILINE)
      if not match:
        raise ValueError("historical WaldD missing")
      extracted[(method, "D")] = tuple(float(value) for value in match.groups())
    else:
      extracted[(method, "D")] = extracted[(method, "C")]
  differences = []
  for row in tests:
    case = row["case"]
    for method, statistic, pvalue in (("Wald", row["wald"], row["wald_p"]), ("LR", row["likelihood_ratio"], row["likelihood_ratio_p"]), ("LMdirect", row["score_information"], row["score_information_p"]), ("LMaux", row["score_opg"], row["score_opg_p"])):
      expected = extracted[(method, case)]
      for field, actual, printed in zip(("statistic", "p_value"), (float(statistic), float(pvalue)), expected, strict=True):
        difference = abs(actual - printed)
        # The historical Stata log prints rounded values from its separately
        # rounded ASCII source.  Retain a tight displayed-value gate while
        # reporting the small source-rounding discrepancy explicitly.
        bound = 3e-6 if field == "statistic" else 1e-7
        if difference > bound:
          raise ValueError(f"{method}{case} differs from historical display: {actual} vs {printed}")
        differences.append(difference)
  return extracted, differences


def main():
  parser = argparse.ArgumentParser(description=__doc__)
  parser.add_argument("binary", type=Path)
  parser.add_argument("author_directory", type=Path)
  parser.add_argument("fresh_output_directory", type=Path)
  args = parser.parse_args()
  binary, author, output = args.binary.resolve(), args.author_directory.resolve(), args.fresh_output_directory.resolve()
  if output.exists():
    raise ValueError(f"fresh output directory already exists: {output}")
  source, log = source_audit(author)
  result = invoke(binary, author / "mma07p1mltests.asc", output)
  if result.returncode != 0:
    raise RuntimeError(result.stderr or result.stdout)
  fits = fit_map(output / "fits.csv")
  covariance = check_covariance(output / "covariance.csv", source, fits["full"])
  check_source(output / "source.csv", source)
  restricted_checks(output / "restricted_rows.csv", source, fits)
  tests = schema(output / "tests.csv", TEST_FIELDS)
  test_checks(output / "tests.csv", source, fits, covariance)
  reference = output / "reference"
  subprocess.run(["Rscript", str(HERE / "reference.R"), str(author / "mma07p1mltests.asc"), str(reference)], check=True)
  compare_reference(output, reference)
  _, differences = author_extract(log, tests)
  controls(binary, author, output)
  replay(binary, author, output)
  print(f"PASS: 200 exact source rows, 4 fits, 4 tests/32 historical fields, 600 restricted diagnostics, covariance identities, R comparison, replay and failure guards; historical max display discrepancy {max(differences):.3g}")


if __name__ == "__main__":
  main()
