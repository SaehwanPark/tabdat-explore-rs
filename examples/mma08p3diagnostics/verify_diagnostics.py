#!/usr/bin/env python3
"""Independently audit the Chapter 8 Poisson model diagnostics."""

import argparse
import csv
import hashlib
import math
from pathlib import Path
import re
import subprocess


HERE = Path(__file__).resolve().parent
OBS = 100
AUTHOR_SHA256 = {
  "mma08p3diagnostics.asc": "fd5408957a9adbd62e5c600638d59a8c209254173bc0f0bb36ed2d10c3492655",
  "mma08p3diagnostics.do": "899b7089062dba7cc3fb19c3ab8c01a1a10bcf2554d346a4871f88f69345cb17",
  "mma08p3diagnostics.txt": "cbb63101e6eb8c05136e2c6aa09393b35989d2cac128953752f8ec3e20f4c4a3",
}
SOURCE_FIELDS = ("source_row", "y", "x2", "x3")
FIT_FIELDS = ("model", "observations", "parameters", "residual_df", "intercept", "slope", "quadratic", "total_ss_mean", "explained_ss_mean", "residual_ss_mean", "weighted_total_ss_mean", "weighted_residual_ss_mean", "author_regression_se", "residual_rmse_df", "null_log_likelihood", "fit_log_likelihood", "saturated_log_likelihood", "r2_residual", "r2_explained", "r2_correlation", "r2_weighted", "r2_deviance", "r2_mcfadden")
RESIDUAL_FIELDS = ("model", "source_row", "mean", "raw", "pearson", "deviance")
SUMMARY_FIELDS = ("model", "residual", "observations", "mean", "sd", "min", "max")
CORRELATION_FIELDS = ("model", "first", "second", "correlation")
ARTIFACTS = ("source.csv", "fits.csv", "residuals.csv", "residual_summary.csv", "residual_correlations.csv")


def rows(path):
  with path.open(newline="") as stream:
    return list(csv.DictReader(stream))


def close(actual, expected, label, tolerance=3e-7):
  actual, expected = float(actual), float(expected)
  if not math.isfinite(actual) or not math.isfinite(expected) or abs(actual - expected) > tolerance * (1 + abs(expected)):
    raise ValueError(f"{label}: {actual!r} != {expected!r}")


def schema(path, fields):
  data = rows(path)
  if not data or tuple(data[0]) != fields:
    raise ValueError(f"{path.name}: schema changed")
  return data


def solve(matrix, vector):
  n = len(vector); work = [list(row) + [value] for row, value in zip(matrix, vector, strict=True)]
  for column in range(n):
    pivot = max(range(column, n), key=lambda row: abs(work[row][column]))
    if abs(work[pivot][column]) < 1e-14:
      raise ValueError("singular Poisson information matrix")
    work[column], work[pivot] = work[pivot], work[column]
    scale = work[column][column]; work[column] = [value / scale for value in work[column]]
    for row in range(n):
      if row != column:
        scale = work[row][column]
        work[row] = [a - scale * b for a, b in zip(work[row], work[column], strict=True)]
  return [work[row][-1] for row in range(n)]


def poisson_fit(y, design):
  parameters = [0.0] * len(design[0])
  for _ in range(100):
    eta = [math.fsum(a * b for a, b in zip(row, parameters, strict=True)) for row in design]
    means = [math.exp(value) for value in eta]
    score = [math.fsum(row[j] * (outcome - mean) for row, outcome, mean in zip(design, y, means, strict=True)) for j in range(len(parameters))]
    information = [[math.fsum(mean * row[i] * row[j] for row, mean in zip(design, means, strict=True)) for j in range(len(parameters))] for i in range(len(parameters))]
    step = solve(information, score); parameters = [a + b for a, b in zip(parameters, step, strict=True)]
    if max(abs(value) for value in step) < 1e-13:
      break
  eta = [math.fsum(a * b for a, b in zip(row, parameters, strict=True)) for row in design]
  means = [math.exp(value) for value in eta]
  log_likelihood = math.fsum(outcome * value - mean - math.lgamma(outcome + 1) for outcome, value, mean in zip(y, eta, means, strict=True))
  return parameters, means, log_likelihood


def source_audit(author):
  for name, digest in AUTHOR_SHA256.items():
    path = author / name
    if not path.is_file() or hashlib.sha256(path.read_bytes()).hexdigest() != digest:
      raise ValueError(f"{name}: author SHA-256 mismatch")
  program = (author / "mma08p3diagnostics.do").read_text(errors="replace")
  for fact in ("set seed 10001", "set obs 100", "rndpoix(mupoiss)", "global XLIST x3 x3sq", "gen x3sq = x3*x3"):
    if fact not in program:
      raise ValueError(f"author source fact missing: {fact}")
  source = []
  for line in (author / "mma08p3diagnostics.asc").read_text().splitlines():
    if line.strip():
      y, x2, x3 = line.split(); source.append((int(y), float(x2), float(x3)))
  if len(source) != OBS or any(row[0] < 0 or not all(math.isfinite(value) for value in row[1:]) for row in source):
    raise ValueError("author source sample changed")
  return source, (author / "mma08p3diagnostics.txt").read_text(errors="replace")


def check_source(path, source):
  data = schema(path, SOURCE_FIELDS)
  if len(data) != OBS:
    raise ValueError("source row count changed")
  for index, (row, values) in enumerate(zip(data, source, strict=True), 1):
    if int(row["source_row"]) != index or int(row["y"]) != values[0]:
      raise ValueError(f"source key mismatch at row {index}")
    for field, expected in zip(SOURCE_FIELDS[2:], values[1:], strict=True):
      if float(row[field]) != expected:
        raise ValueError(f"source {field} mismatch at row {index}")


def correlation(left, right):
  mean_left, mean_right = math.fsum(left) / len(left), math.fsum(right) / len(right)
  numerator = math.fsum((a - mean_left) * (b - mean_right) for a, b in zip(left, right, strict=True))
  denominator = math.sqrt(math.fsum((a - mean_left) ** 2 for a in left) * math.fsum((b - mean_right) ** 2 for b in right))
  return numerator / denominator


def independent_models(source):
  y = [row[0] for row in source]; x3 = [row[2] for row in source]
  null_design = [[1.0] for _ in source]
  designs = (("linear", [[1.0, value] for value in x3]), ("quadratic", [[1.0, value, value * value] for value in x3]))
  null_parameters, _, null_ll = poisson_fit(y, null_design)
  saturated_ll = math.fsum(-outcome + (outcome * math.log(outcome) if outcome else 0.0) - math.lgamma(outcome + 1) for outcome in y)
  results = []
  for name, design in designs:
    parameters, means, fit_ll = poisson_fit(y, design); ybar = math.fsum(y) / OBS
    raw = [outcome - mean for outcome, mean in zip(y, means, strict=True)]
    total = math.fsum((outcome - ybar) ** 2 for outcome in y) / OBS
    explained = math.fsum((mean - ybar) ** 2 for mean in means) / OBS
    residual = math.fsum(value * value for value in raw) / OBS
    weighted_total = math.fsum((outcome - ybar) ** 2 / mean for outcome, mean in zip(y, means, strict=True)) / OBS
    weighted_residual = math.fsum(value * value / mean for value, mean in zip(raw, means, strict=True)) / OBS
    residual_df = OBS - len(parameters)
    results.append({"name": name, "parameters": parameters, "means": means, "raw": raw, "null_ll": null_ll, "fit_ll": fit_ll, "sat_ll": saturated_ll, "residual_df": residual_df, "total": total, "explained": explained, "residual": residual, "weighted_total": weighted_total, "weighted_residual": weighted_residual, "author_se": math.sqrt(residual / residual_df), "rmse_df": math.sqrt(math.fsum(value * value for value in raw) / residual_df), "r2_residual": 1 - residual / total, "r2_explained": explained / total, "r2_correlation": correlation(y, means) ** 2, "r2_weighted": 1 - weighted_residual / weighted_total, "r2_deviance": (fit_ll - null_ll) / (saturated_ll - null_ll), "r2_mcfadden": 1 - fit_ll / null_ll})
  return results


def check_fits(path, results):
  data = schema(path, FIT_FIELDS)
  if [row["model"] for row in data] != ["linear", "quadratic"]:
    raise ValueError("fit model order changed")
  for row, result in zip(data, results, strict=True):
    p = result["parameters"]
    if int(row["observations"]) != OBS or int(row["parameters"]) != len(p) or int(row["residual_df"]) != result["residual_df"]:
      raise ValueError(f"{result['name']} fit metadata changed")
    values = (("intercept", p[0]), ("slope", p[1]), ("total_ss_mean", result["total"]), ("explained_ss_mean", result["explained"]), ("residual_ss_mean", result["residual"]), ("weighted_total_ss_mean", result["weighted_total"]), ("weighted_residual_ss_mean", result["weighted_residual"]), ("author_regression_se", result["author_se"]), ("residual_rmse_df", result["rmse_df"]), ("null_log_likelihood", result["null_ll"]), ("fit_log_likelihood", result["fit_ll"]), ("saturated_log_likelihood", result["sat_ll"]), ("r2_residual", result["r2_residual"]), ("r2_explained", result["r2_explained"]), ("r2_correlation", result["r2_correlation"]), ("r2_weighted", result["r2_weighted"]), ("r2_deviance", result["r2_deviance"]), ("r2_mcfadden", result["r2_mcfadden"]))
    for field, expected in values:
      close(row[field], expected, f"{result['name']} {field}")
    if result["name"] == "linear":
      if row["quadratic"] != "": raise ValueError("linear quadratic coefficient should be blank")
    else:
      close(row["quadratic"], p[2], "quadratic coefficient")


def residual_values(result, source):
  y = [row[0] for row in source]; values = {"raw": result["raw"], "pearson": [], "deviance": []}
  for outcome, mean in zip(y, result["means"], strict=True):
    raw = outcome - mean; values["pearson"].append(raw / math.sqrt(mean))
    deviance = 2 * ((outcome * math.log(outcome / mean) if outcome else 0.0) - raw)
    values["deviance"].append(math.copysign(math.sqrt(max(0.0, deviance)), raw))
  return values


def check_residuals(path, source, results):
  data = schema(path, RESIDUAL_FIELDS)
  if len(data) != OBS * 2: raise ValueError("residual row count changed")
  for result in results:
    actual = [row for row in data if row["model"] == result["name"]]
    if len(actual) != OBS: raise ValueError("residual model count changed")
    values = residual_values(result, source)
    for index, row in enumerate(actual, 1):
      if int(row["source_row"]) != index: raise ValueError("residual source order changed")
      close(row["mean"], result["means"][index - 1], f"{result['name']} mean {index}")
      for field in ("raw", "pearson", "deviance"):
        close(row[field], values[field][index - 1], f"{result['name']} {field} {index}")
  return {result["name"]: residual_values(result, source) for result in results}


def check_summary(path, results, residuals):
  data = schema(path, SUMMARY_FIELDS)
  if len(data) != 6: raise ValueError("residual summary row count changed")
  for row in data:
    result = next((item for item in results if item["name"] == row["model"]), None)
    if result is None or row["residual"] not in residuals[result["name"]]: raise ValueError("residual summary key changed")
    values = residuals[result["name"]][row["residual"]]; mean = math.fsum(values) / OBS
    sd = math.sqrt(math.fsum((value - mean) ** 2 for value in values) / (OBS - 1))
    if int(row["observations"]) != OBS: raise ValueError("residual summary observations changed")
    for field, expected in (("mean", mean), ("sd", sd), ("min", min(values)), ("max", max(values))): close(row[field], expected, f"summary {row['model']} {row['residual']} {field}")


def check_correlations(path, residuals):
  data = schema(path, CORRELATION_FIELDS)
  if len(data) != 6: raise ValueError("correlation row count changed")
  for row in data:
    values = residuals.get(row["model"]); pair = (row["first"], row["second"])
    if values is None or pair not in (("raw", "pearson"), ("raw", "deviance"), ("pearson", "deviance")): raise ValueError("correlation key changed")
    close(row["correlation"], correlation(values[pair[0]], values[pair[1]]), f"correlation {row['model']} {pair}")


def compare_reference(native, reference):
  for name, fields in (("source.csv", SOURCE_FIELDS), ("fits.csv", FIT_FIELDS), ("residuals.csv", RESIDUAL_FIELDS), ("residual_summary.csv", SUMMARY_FIELDS), ("residual_correlations.csv", CORRELATION_FIELDS)):
    actual, expected = schema(native / name, fields), schema(reference / name, fields)
    if len(actual) != len(expected): raise ValueError(f"{name}: R count differs")
    for index, (left, right) in enumerate(zip(actual, expected, strict=True), 1):
      for field in fields:
        if field in ("model", "residual", "first", "second"):
          if left[field] != right[field]: raise ValueError(f"{name} row {index} {field} differs")
        elif field in ("source_row", "observations", "parameters", "residual_df"):
          if int(left[field]) != int(right[field]): raise ValueError(f"{name} row {index} {field} differs")
        elif left[field] == "" or right[field] == "":
          if left[field] != right[field]: raise ValueError(f"{name} row {index} {field} blankness differs")
        else: close(left[field], right[field], f"{name} row {index} {field}", 4e-7)


def historical(log, quadratic, summary, correlations):
  patterns = {
    "author_regression_se": r"standard error of regression:\s+([-+.\d]+)",
    "total_ss_mean": r"totalss:\s+([-+.\d]+)",
    "explained_ss_mean": r"explainedss:\s+([-+.\d]+)",
    "residual_ss_mean": r"residualss:\s+([-+.\d]+)",
    "r2_residual": r"RsqRES:\s+([-+.\d]+)",
    "r2_explained": r"RsqEXP:\s+([-+.\d]+)",
    "r2_correlation": r"RsqCOR:\s+([-+.\d]+)",
    "r2_weighted": r"RsqWRSS:\s+([-+.\d]+)",
    "r2_deviance": r"RsqRG:\s+([-+.\d]+)",
    "r2_mcfadden": r"RsqQ:\s+([-+.\d]+)",
  }
  discrepancies = []
  result_fields = {"author_regression_se": "author_se", "total_ss_mean": "total", "explained_ss_mean": "explained", "residual_ss_mean": "residual"}
  for field, pattern in patterns.items():
    matches = re.findall(pattern, log)
    if not matches: raise ValueError(f"historical {field} missing")
    discrepancies.append(abs(float(quadratic[result_fields.get(field, field)]) - float(matches[-1])))
  rows_by_key = {(row["residual"], row["model"]): row for row in summary}
  for residual, field, pattern in (("raw", "mean", r"raw\s+\|\s+100\s+([-+.\deE]+)\s+([-+.\deE]+)\s+([-+.\deE]+)\s+([-+.\deE]+)"), ("pearson", "mean", r"Pearson\s+\|\s+100\s+([-+.\deE]+)\s+([-+.\deE]+)\s+([-+.\deE]+)\s+([-+.\deE]+)"), ("deviance", "mean", r"deviance\s+\|\s+100\s+([-+.\deE]+)\s+([-+.\deE]+)\s+([-+.\deE]+)\s+([-+.\deE]+)")):
    match = re.search(pattern, log)
    if match: discrepancies.extend(abs(float(rows_by_key[(residual, "quadratic")][key]) - float(value)) for key, value in zip(("mean", "sd", "min", "max"), match.groups(), strict=True))
  for pair, value in ((("raw", "pearson"), .9852), (("raw", "deviance"), .9625), (("pearson", "deviance"), .9818)):
    row = next(row for row in correlations if row["model"] == "quadratic" and (row["first"], row["second"]) == pair)
    discrepancies.append(abs(float(row["correlation"]) - value))
  return max(discrepancies)


def controls(binary, author, root):
  occupied = root / "occupied"; occupied.mkdir(); sentinel = occupied / "sentinel.txt"; sentinel.write_text("preserve\n")
  result = subprocess.run([str(binary), str(author / "mma08p3diagnostics.asc"), str(occupied)], capture_output=True, text=True)
  if result.returncode == 0 or "already exists" not in result.stdout + result.stderr or sentinel.read_text() != "preserve\n" or any((occupied / name).exists() for name in ARTIFACTS): raise ValueError("occupied output was not preserved")
  malformed = root / "malformed.asc"; malformed.write_text("1 0 0\nnot numeric\n")
  invalid = root / "invalid"; result = subprocess.run([str(binary), str(malformed), str(invalid)], capture_output=True, text=True)
  if result.returncode == 0 or invalid.exists(): raise ValueError("malformed source published output")
  constant_source = root / "constant.asc"
  constant_source.write_text("".join(f"1 0 {value}\n" for value in range(6)))
  constant = root / "constant"
  result = subprocess.run([str(binary), str(constant_source), str(constant)], capture_output=True, text=True)
  if result.returncode != 0: raise ValueError(f"constant-count control failed: {result.stderr}")
  fits = schema(constant / "fits.csv", FIT_FIELDS)
  for row in fits:
    if any(row[field] != "" for field in ("r2_residual", "r2_explained", "r2_correlation", "r2_weighted", "r2_deviance")) or float(row["r2_mcfadden"]) != 0.0:
      raise ValueError("constant-count variance R-squared handling changed")
  correlations = schema(constant / "residual_correlations.csv", CORRELATION_FIELDS)
  if any(row["correlation"] != "" for row in correlations):
    raise ValueError("constant-count correlations should be blank")
  for name in ARTIFACTS:
    for line in (constant / name).read_text().splitlines()[1:]:
      if any(token.lower() in ("nan", "inf", "-inf", "+inf") for token in line.split(",")):
        raise ValueError(f"constant-count {name} contains nonfinite output")


def replay(binary, author, root):
  first, second = root / "replay_a", root / "replay_b"
  for output in (first, second):
    result = subprocess.run([str(binary), str(author / "mma08p3diagnostics.asc"), str(output)], capture_output=True, text=True)
    if result.returncode != 0: raise ValueError(f"replay failed: {result.stderr}")
  for name in ARTIFACTS:
    if (first / name).read_bytes() != (second / name).read_bytes(): raise ValueError(f"replay {name} is not byte-identical")


def main():
  parser = argparse.ArgumentParser(description=__doc__)
  parser.add_argument("binary", type=Path); parser.add_argument("author_directory", type=Path); parser.add_argument("fresh_output_directory", type=Path)
  args = parser.parse_args(); binary, author, output = args.binary.resolve(), args.author_directory.resolve(), args.fresh_output_directory.resolve()
  if output.exists(): raise ValueError(f"fresh output exists: {output}")
  source, log = source_audit(author)
  result = subprocess.run([str(binary), str(author / "mma08p3diagnostics.asc"), str(output)], capture_output=True, text=True)
  if result.returncode != 0: raise RuntimeError(result.stderr or result.stdout)
  check_source(output / "source.csv", source)
  results = independent_models(source)
  check_fits(output / "fits.csv", results)
  residuals = check_residuals(output / "residuals.csv", source, results)
  check_summary(output / "residual_summary.csv", results, residuals)
  correlations = schema(output / "residual_correlations.csv", CORRELATION_FIELDS)
  check_correlations(output / "residual_correlations.csv", residuals)
  reference = output / "reference"
  subprocess.run(["Rscript", str(HERE / "reference.R"), str(author / "mma08p3diagnostics.asc"), str(reference)], check=True)
  compare_reference(output, reference)
  discrepancy = historical(log, next(item for item in results if item["name"] == "quadratic"), schema(output / "residual_summary.csv", SUMMARY_FIELDS), correlations)
  controls(binary, author, output); replay(binary, author, output)
  print(f"PASS: 100 exact source rows, independent linear/quadratic Poisson diagnostics, residual identities/summaries/correlations, R comparison, replay and failure guards; max historical discrepancy {discrepancy:.3g}")


if __name__ == "__main__":
  main()
