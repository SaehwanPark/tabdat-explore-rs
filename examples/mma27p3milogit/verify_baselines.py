#!/usr/bin/env python3
"""Verify the complete-case and mean-fill logits on all four author exports."""

import argparse
import csv
import hashlib
import json
import math
from pathlib import Path
import re
import sys


HERE = Path(__file__).resolve().parent
LINEAR = HERE.parent / "mma27p1milinear"
sys.path.insert(0, str(LINEAR))
from verify_cases import CASES, check_source, run


PREDICTIONS = "logit_baseline_predictions.csv"
PARAMETERS = ("intercept", "x1", "x2")
FITS = ("listwise", "filled")
SUMMARY = {
  "observations": "observation_count", "events": "event_count",
  "log_likelihood": "log_likelihood", "null_log_likelihood": "null_log_likelihood",
  "lr_statistic": "likelihood_ratio", "lr_df": "likelihood_ratio_df",
  "lr_p_value": "likelihood_ratio_p_value", "mcfadden_r_squared": "mcfadden_r_squared",
}
COEFFICIENT = {
  "estimate": "value", "standard_error": "standard_error", "statistic": "statistic",
  "p_value": "p_value", "lower": "confidence_lower", "upper": "confidence_upper",
}


def read_csv(path, key):
  with path.open(newline="") as file:
    rows = list(csv.DictReader(file))
  index = {tuple(row[field] for field in key): row for row in rows}
  if len(index) != len(rows):
    raise ValueError(f"{path}: duplicate reference key")
  return index


def compare(actual, expected, label, relative=False):
  expected = float(expected)
  scale = abs(expected) if relative and expected else max(1, abs(expected))
  error = abs(float(actual) - expected) / scale
  if not math.isfinite(error) or error > (2e-8 if relative else 2e-9):
    raise ValueError(f"{label}: {actual} differs from R {expected}")
  return error


def author_fits(path):
  log = path.read_bytes()
  if hashlib.sha256(log).hexdigest() != "f0ad6bb6f5edb462cad93e5796d55a77ffcc98fa935e871b50d7c45823a20cc0":
    raise ValueError(f"{path}: author log SHA-256 mismatch")
  blocks = re.split(r"^Column [23]: [^\r\n]+", log.decode("ascii"), flags=re.MULTILINE)[1:]
  if len(blocks) != 8:
    raise ValueError("expected four pairs of author logit reports")
  return blocks


def compare_author(fit, block, label, iterations):
  obs = re.search(r"Number of obs\s*=\s*(\d+)", block)
  if not obs or fit["observation_count"] != int(obs[1]):
    raise ValueError("native sample count differs from author log")

  def check(actual, printed, extra=0):
    digits = len(printed.partition(".")[2])
    error = abs(actual - float(printed))
    if error > 0.5 * 10 ** -digits + extra + 1e-12:
      raise ValueError(f"author log: {actual} differs from printed {printed}")

  for pattern, key, extra in [(r"Log likelihood", "log_likelihood", 2e-6),
                              (r"LR chi2\(2\)", "likelihood_ratio", 2e-6),
                              (r"Pseudo R2", "mcfadden_r_squared", 2e-8)]:
    check(fit[key], re.search(pattern + r"\s*=\s*([-\d.]+)", block)[1], extra)
  for row in fit["coefficients"]:
    name = row["name"].removesuffix("_filled")
    pattern = r"_cons" if name == "intercept" else name + r"(?:missing|meanimpute)"
    line = re.search(r"^\s*" + pattern + r"\s*\|([^\r\n]+)", block, re.MULTILINE)
    expected = iterations[(label, name)]
    estimate, se = float(expected["estimate"]), float(expected["standard_error"])
    statistic = estimate / se
    half_width = 1.959963984540054 * se
    values = (estimate, se, statistic, math.erfc(abs(statistic) / math.sqrt(2)),
              estimate - half_width, estimate + half_width)
    printed = line[1].split()
    for value, displayed in zip(values, printed, strict=True):
      check(value, displayed, 1e-7)
    check(row["value"], printed[0], 1e-7)


def verify_case(binary, source, work, metadata, author):
  digest, missing, both, events = metadata
  raw = source.read_bytes()
  if hashlib.sha256(raw).hexdigest() != digest:
    raise ValueError(f"{source}: author SHA-256 mismatch")
  work.mkdir()
  prepared = work / "missing.csv"
  run("sh", LINEAR / "prepare.sh", source, prepared)
  check_source(prepared, raw, missing, both, events)
  reference = work / "reference"
  steps = []
  if author:
    last_steps = [re.findall(r"^Iteration (\d+):", block.split("Number of obs", 1)[0], re.MULTILINE)[-1]
                  for block in author]
    if last_steps[0] != last_steps[1]:
      raise ValueError(f"{source}: distinct last Stata iterations")
    steps = last_steps[:1]
  run("Rscript", HERE / "baseline_reference.R", prepared, reference, *steps)
  text = work / "text"
  text.mkdir()
  (text / "missing.csv").write_bytes(prepared.read_bytes())
  for mode, directory, name in [("--json", work, "native.jsonl"), ("--text", text, "native.txt")]:
    with (directory / name).open("w") as out:
      run(binary, mode, "-f", HERE / "baseline.td", cwd=directory, stdout=out)
  if (work / PREDICTIONS).read_bytes() != (text / PREDICTIONS).read_bytes():
    raise ValueError(f"{source}: text and JSON exports differ")
  if (text / "native.txt").read_text().count("Binary logit maximum likelihood") != 2:
    raise ValueError(f"{source}: expected two terminal logit reports")

  results = list(map(json.loads, (work / "native.jsonl").read_text().splitlines()))
  fits = [row["data"] for row in results if row["result_type"] == "BinaryLogitResult"]
  counts, = [row["data"]["rows"][0] for row in results if row["result_type"] == "TableResult"
             and row["data"]["headers"][0] == "rows_total"]
  if counts[:6] != [1000, events, missing, missing, 1000 - 2 * missing + both, both]:
    raise ValueError(f"{source}: native sample or missingness changed")
  if results[-1]["data"]["estimation_family"] != "logit":
    raise ValueError(f"{source}: filled logit was not retained")

  predictions = read_csv(work / PREDICTIONS, ("source_row",))
  raw_rows = read_csv(prepared, ("source_row",))
  expected = read_csv(reference / PREDICTIONS, ("source_row",))
  if list(predictions) != list(raw_rows) or list(expected) != list(raw_rows):
    raise ValueError(f"{source}: prediction row identities or order differ")
  for predictor, mean in zip(("x1", "x2"), counts[6:], strict=True):
    observed = [float(row[predictor]) for row in raw_rows.values() if row[predictor]]
    compare(mean, math.fsum(observed) / len(observed), predictor)
  errors = []
  complete_indices = []
  largest_prediction_error = 0.0
  for index, (key, row) in enumerate(predictions.items()):
    for name, value in raw_rows[key].items():
      if (float(value) if value else None) != (float(row[name]) if row[name] else None):
        raise ValueError(f"{source}: changed source value in row {key}, {name}")
    for predictor in ("x1", "x2"):
      if row[f"{predictor}_missing"] != str(int(not row[predictor])):
        raise ValueError(f"{source}: wrong missingness flag in row {key}")
    complete = bool(row["x1"] and row["x2"])
    if complete:
      complete_indices.append(index)
    fitted_fields = ["x1_filled", "x2_filled", "filled_probability"]
    if bool(row["listwise_probability"]) != complete:
      raise ValueError(f"{source}: wrong listwise prediction sample in row {key}")
    if complete:
      fitted_fields.append("listwise_probability")
    for name in fitted_fields:
      error = compare(row[name], expected[key][name], (key, name))
      largest_prediction_error = max(largest_prediction_error, error)

  summaries = read_csv(reference / "baseline_summary.csv", ("fit",))
  coefficients = read_csv(reference / "baseline_coefficients.csv", ("fit", "parameter"))
  covariance = read_csv(reference / "baseline_covariance.csv", ("fit", "parameter_a", "parameter_b"))
  for label, fit, indices in zip(FITS, fits, (complete_indices, list(range(1000))), strict=True):
    if (fit["sample"]["retained_indices"] != indices or not fit["converged"]
        or fit["covariance"] != "model_based_fisher_information"
        or fit["reference_distribution"] != "asymptotic_standard_normal"):
      raise ValueError(f"{source}: unexpected {label} fit metadata")
    for name, key in SUMMARY.items():
      errors.append(compare(fit[key], summaries[(label,)][name], (label, name), name == "lr_p_value"))
    names = PARAMETERS if label == "listwise" else ("intercept", "x1_filled", "x2_filled")
    if [row["name"] for row in fit["coefficients"]] != list(names):
      raise ValueError(f"{source}: unexpected {label} coefficient order")
    for name, row in zip(PARAMETERS, fit["coefficients"], strict=True):
      for field, key in COEFFICIENT.items():
        errors.append(compare(row[key], coefficients[(label, name)][field], (label, name, field),
                              field == "p_value"))
    for i, a in enumerate(PARAMETERS):
      for j, b in enumerate(PARAMETERS):
        errors.append(compare(fit["covariance_matrix"][i][j], covariance[(label, a, b)]["covariance"],
                              (label, a, b)))
  print(f"{source.name}: 1000 keyed rows, {len(complete_indices)} listwise, {len(errors)} R fit fields"
        f" (max scaled error {max(errors):.3g}), max fill/prediction error {largest_prediction_error:.3g}")
  if author:
    historical = read_csv(reference / "baseline_author_iterations.csv", ("fit", "parameter"))
    for label, fit, block in zip(FITS, fits, author, strict=True):
      compare_author(fit, block, label, historical)
    print(f"  Stata counts, likelihood, coefficients and inference verified at recorded Newton step {steps[0]}")


def main():
  parser = argparse.ArgumentParser(description=__doc__)
  parser.add_argument("binary", type=Path)
  parser.add_argument("source_directory", type=Path)
  parser.add_argument("fresh_output_directory", type=Path)
  parser.add_argument("--author-log", type=Path, help="also compare the pinned Stata log")
  args = parser.parse_args()
  author = author_fits(args.author_log) if args.author_log else None
  args.fresh_output_directory.mkdir()
  for i in range(4):
    case = f"logit{i + 1}"
    verify_case(args.binary.resolve(), args.source_directory / f"mma27{case}.asc",
                args.fresh_output_directory.resolve() / case, CASES[case],
                author[2 * i:2 * i + 2] if author else None)


if __name__ == "__main__":
  main()
