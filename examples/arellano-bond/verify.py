#!/usr/bin/env python3
"""Compare native difference GMM with the independent EmplUK R reference."""

import argparse
import csv
import json
import math
from pathlib import Path
import subprocess

HERE = Path(__file__).resolve().parent
MODES = {
  "one_step": "",
  "one_step_robust": " robust",
  "two_step": " twostep",
  "two_step_robust": " twostep robust",
}


def read_rows(path):
  with path.open() as stream:
    return list(csv.DictReader(stream))


def near(value, expected, label, tolerance=5e-9):
  if not math.isclose(value, float(expected), rel_tol=tolerance, abs_tol=tolerance):
    raise ValueError(f"{label}: native {value}, reference {expected}")


def fit_mode(tabdat, directory, name, options):
  commands = [str(tabdat), "--json", "-c", "use empluk.csv", "-c",
    "xtabond y wage, id(firm) time(year) instlag(2) maxlag(6) collapse" + options]
  if name != "one_step_robust":
    commands.extend(["-c", "estat overid"])
  commands.extend(["-c", "estat abond", "-c", "predict fitted_change, xb", "-c", "predict difference_residual, residuals",
    "-c", f"export {name}_predictions.csv", "-c", "status"])
  result = subprocess.run(commands, cwd=directory, capture_output=True, text=True)
  if result.returncode:
    raise RuntimeError(result.stderr or result.stdout)
  (directory / f"{name}.jsonl").write_text(result.stdout)
  records = [json.loads(line) for line in result.stdout.splitlines()]
  fit, = [record["data"] for record in records if record["result_type"] == "DifferenceGmmResult"]
  serial, = [record["data"] for record in records if record["result_type"] == "DifferenceGmmSerialCorrelationResult"]
  if serial["tests"] != fit["serial_correlation"]:
    raise ValueError("retained residual diagnostics differ from the fit")
  if name != "one_step_robust":
    overid, = [record["data"] for record in records if record["result_type"] == "DifferenceGmmOveridResult"]
    if overid["test"] != fit["overidentification"]:
      raise ValueError("retained overidentification test differs from the fit")
  status, = [record["data"] for record in records if record["result_type"] == "StatusResult"]
  if status["estimation_family"] != "dynamic_panel":
    raise ValueError("the fitted family was not retained")
  return fit


def verify_sample(fit, source, expected, mode):
  rows = fit["equations"]
  if fit["candidate_rows"] != len(source) or len(rows) != len(expected):
    raise ValueError("the original panel or estimation-row count differs")
  if fit["retained_units"] != len({row["firm"] for row in expected}):
    raise ValueError("the retained unit count differs")
  instruments = [f"L{lag}.y" for lag in range(2, 7)] + ["D.wage"]
  if fit["instrument_names"] != instruments:
    raise ValueError("instrument names or order differ")
  index = {(row["firm"], int(row["year"])): row for row in source}
  target = {(row["firm"], int(row["year"])): row for row in expected}
  if {(row["unit"], row["time"]) for row in rows} != set(target):
    raise ValueError("the retained exact-period equations differ")
  previous = 0
  for row in rows:
    unit, year = row["unit"], row["time"]
    if row["source_row"] <= previous or source[row["source_row"] - 1] != index[(unit, year)]:
      raise ValueError("source-row identity or order differs")
    previous = row["source_row"]
    reference = target[(unit, year)]
    near(row["response_difference"], reference["y_diff"], "response difference")
    near(row["design"][0], reference["lag_y_diff"], "lagged difference")
    near(row["design"][1], reference["wage_diff"], "covariate difference")
    for lag, value in enumerate(row["instruments"][:-1], 2):
      instrument = index.get((unit, year - lag))
      near(value, instrument["y"] if instrument else 0.0, f"outcome instrument L{lag}")
    near(row["instruments"][-1], reference["wage_diff"], "strictly exogenous instrument")
    step = "two" if mode.startswith("two_step") else "one"
    near(row["fitted_difference"], reference[f"fit_{step}"], "fitted change")
    near(row["residual"], reference[f"residual_{step}"], "transformed residual")


def verify_predictions(fit, path, source):
  rows = read_rows(path)
  equations = {row["source_row"]: row for row in fit["equations"]}
  for index, (prediction, raw) in enumerate(zip(rows, source, strict=True), 1):
    if prediction["firm"] != raw["firm"] or prediction["year"] != raw["year"]:
      raise ValueError("predict changed the physical row order")
    equation = equations.get(index)
    if equation is None:
      if prediction["fitted_change"] or prediction["difference_residual"]:
        raise ValueError("a source row without lagged differences received a prediction")
      continue
    near(float(prediction["fitted_change"]), equation["fitted_difference"], "materialized fitted change")
    near(float(prediction["difference_residual"]), equation["residual"], "materialized residual")


def main():
  parser = argparse.ArgumentParser(description=__doc__)
  parser.add_argument("tabdat", type=Path)
  parser.add_argument("output", type=Path)
  args = parser.parse_args()
  directory = args.output.resolve()
  subprocess.run(["Rscript", str(HERE / "reference.R"), str(directory)], check=True)
  fits = {mode: fit_mode(args.tabdat.resolve(), directory, mode, options)
    for mode, options in MODES.items()}
  terms = ["L1.y", "wage"]
  coefficients = read_rows(directory / "fits.csv")
  if {(row["mode"], row["term"]) for row in coefficients} != {
    (mode, term) for mode in MODES for term in terms
  } or len(coefficients) != 8:
    raise ValueError("R coefficient inventory differs")
  for row in coefficients:
    fit = fits[row["mode"]]
    if [c["name"] for c in fit["coefficients"]] != terms:
      raise ValueError("coefficient labels differ")
    coefficient = fit["coefficients"][terms.index(row["term"])]
    near(coefficient["value"], row["estimate"], "coefficient")
    near(coefficient["standard_error"], row["se"], "standard error")
  for row in read_rows(directory / "covariance.csv"):
    value = fits[row["mode"]]["covariance"][terms.index(row["row_term"])][terms.index(row["column_term"])]
    near(value, row["value"], "covariance")
  for row in read_rows(directory / "overid.csv"):
    test = fits[row["mode"]]["overidentification"]
    near(test["statistic"], row["statistic"], "overidentification statistic")
    near(test["p_value"], row["p_value"], "overidentification tail")
    if test["degrees_of_freedom"] != int(row["df"]):
      raise ValueError("overidentification degrees of freedom differ")
  serial = read_rows(directory / "serial.csv")
  if len(serial) != 8 or {(row["mode"], int(row["order"])) for row in serial} != {
    (mode, order) for mode in MODES for order in (1, 2)
  }:
    raise ValueError("R residual diagnostic inventory differs")
  for row in serial:
    test = fits[row["mode"]]["serial_correlation"][int(row["order"]) - 1]
    if test["order"] != int(row["order"]) or test["pairs"] != int(row["pairs"]):
      raise ValueError("serial-test order or exact-period pair count differs")
    near(test["statistic"], row["statistic"], "serial-test statistic")
    near(test["p_value"], row["p_value"], "serial-test p-value")
  if fits["one_step_robust"]["overidentification"] is not None:
    raise ValueError("unexpected uncorrected robust one-step overidentification test")
  source = read_rows(directory / "empluk.csv")
  expected = read_rows(directory / "equations.csv")
  for mode, fit in fits.items():
    verify_sample(fit, source, expected, mode)
    verify_predictions(fit, directory / f"{mode}_predictions.csv", source)
  print(f"PASS: {len(source)} original rows, {len(expected)} exact-period equations, four fitted modes")


if __name__ == "__main__":
  main()
