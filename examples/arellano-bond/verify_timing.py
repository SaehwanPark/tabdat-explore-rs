#!/usr/bin/env python3
"""Audit timed EmplUK covariate instruments and their two-step fits."""

import argparse
import json
import math
from pathlib import Path
import subprocess

from verify import read_rows

HERE = Path(__file__).resolve().parent
CASES = {
  "predetermined": ("wage", "predetermined(wage)", ("wage",), ()),
  "endogenous": ("wage", "endogenous(wage)", (), ("wage",)),
  "mixed": ("wage cap", "predetermined(wage) endogenous(cap)", ("wage",), ("cap",)),
}


def run_case(tabdat, directory, label, spec):
  variables, timing, predetermined, endogenous = spec
  command = (f"xtabond y {variables}, id(firm) time(year) maxlag(5) collapse twostep robust "
    f"{timing}")
  result = subprocess.run([str(tabdat), "--json", "-c", "use empluk.csv", "-c", command],
    cwd=directory, capture_output=True, text=True)
  if result.returncode:
    raise RuntimeError(result.stderr or result.stdout)
  (directory / f"{label}.jsonl").write_text(result.stdout)
  fit, = [entry["data"] for entry in map(json.loads, result.stdout.splitlines())
    if entry["result_type"] == "DifferenceGmmResult"]
  if (fit["candidate_rows"], fit["retained_units"], len(fit["equations"])) != (1031, 140, 751):
    raise ValueError(f"{label}: wrong estimation sample counts")
  if (tuple(fit.get("predetermined_predictors", ())) != predetermined
      or tuple(fit.get("endogenous_predictors", ())) != endogenous):
    raise ValueError(f"{label}: timed covariates were not retained")
  names = [f"L{lag}.y" for lag in range(2, 6)]
  for variable in variables.split():
    first_lag = 1 if variable in predetermined else 2
    names.extend(f"L{lag}.{variable}" for lag in range(first_lag, 6))
  if fit["instrument_names"] != names:
    raise ValueError(f"{label}: instrument identity or order differs")
  return fit


def main():
  parser = argparse.ArgumentParser(description=__doc__)
  parser.add_argument("tabdat", type=Path)
  parser.add_argument("output", type=Path)
  args = parser.parse_args()
  output = args.output.resolve()
  subprocess.run(["Rscript", str(HERE / "reference_timing.R"), str(output)], check=True)
  fits = {name: run_case(args.tabdat.resolve(), output, name, spec) for name, spec in CASES.items()}
  indices = {name: {entry["name"]: i for i, entry in enumerate(fit["coefficients"])}
    for name, fit in fits.items()}
  largest = 0.0

  def compare(actual, reference, label):
    nonlocal largest
    expected = float(reference)
    if not math.isclose(actual, expected, rel_tol=5e-9, abs_tol=5e-10):
      raise ValueError(f"{label}: native {actual}, R {expected}")
    largest = max(largest, abs(actual-expected))

  terms = read_rows(output / "timing_fits.csv")
  if len(terms) != 7:
    raise ValueError("wrong R coefficient inventory")
  for row in terms:
    case, term = row["case"], row["term"]
    coefficient = fits[case]["coefficients"][indices[case][term]]
    compare(coefficient["value"], row["estimate"], f"{case} {term}")
    compare(coefficient["standard_error"], row["se"], f"{case} {term} SE")
  covariance = read_rows(output / "timing_covariance.csv")
  if len(covariance) != 17:
    raise ValueError("wrong R covariance inventory")
  for row in covariance:
    case = row["case"]
    index = indices[case]
    estimate = fits[case]["covariance"][index[row["row_term"]]][index[row["column_term"]]]
    compare(estimate, row["value"], f"{case} covariance")
  diagnostics = read_rows(output / "timing_diagnostics.csv")
  if len(diagnostics) != 9:
    raise ValueError("wrong R diagnostic inventory")
  for row in diagnostics:
    fit, kind = fits[row["case"]], row["kind"]
    result = fit["overidentification"] if kind == "hansen" else fit["serial_correlation"][int(kind[-1])-1]
    compare(result["statistic"], row["statistic"], f"{row['case']} {kind}")
    compare(result["p_value"], row["p_value"], f"{row['case']} {kind} p-value")
  instruments = {(case, row["unit"], row["time"], column): value
    for case, fit in fits.items() for row in fit["equations"]
    for column, value in enumerate(row["instruments"], 1)}
  source_rows = read_rows(output / "timing_instruments.csv")
  instrument_count = len(instruments)
  for row in source_rows:
    key = row["case"], row["firm"], int(row["year"]), int(row["column"])
    compare(instruments.pop(key), row["value"], f"instrument {key}")
  if instruments:
    raise ValueError("the independent reference did not check every instrument")
  print(f"PASS: three timed fits, {instrument_count} keyed instrument values, max R difference {largest:.3g}")


if __name__ == "__main__":
  main()
