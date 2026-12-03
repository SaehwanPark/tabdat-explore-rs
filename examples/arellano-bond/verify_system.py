#!/usr/bin/env python3
"""Audit native system GMM against the independent EmplUK reference."""

import argparse
import json
import math
from pathlib import Path
import subprocess

from verify import read_rows, verify_predictions

HERE = Path(__file__).resolve().parent
MODES = {"one_step_robust": "", "two_step": "twostep", "two_step_robust": "twostep robust"}
TERMS = ("L1.y", "wage")
INSTRUMENTS = ("L2.y", "L3.y", "L4.y", "L5.y", "level:L1.D.y", "D.wage", "level:wage")


def run(tabdat, output, mode, options, instruments=INSTRUMENTS):
  command = f"xtabond y wage, id(firm) time(year) maxlag(5) collapse system {options}"
  arguments = [str(tabdat), "--json", "-c", "use empluk.csv", "-c", command,
    "-c", "estat abond", "-c", "predict fitted_change, xb",
    "-c", "predict difference_residual, residuals", "-c", f"export {mode}_predictions.csv"]
  if options:
    arguments.extend(["-c", "estat overid"])
  result = subprocess.run(arguments, cwd=output, capture_output=True, text=True)
  if result.returncode:
    raise RuntimeError(result.stderr or result.stdout)
  (output / f"{mode}.jsonl").write_text(result.stdout)
  records = {entry["result_type"]: entry["data"] for entry in map(json.loads, result.stdout.splitlines())}
  fit = records["SystemGmmResult"]
  if (fit["candidate_rows"], fit["retained_units"], len(fit["equations"]),
      len(fit["level_equations"])) != (1031, 140, 751, 891):
    raise ValueError(f"{mode}: system equation inventory differs")
  if tuple(fit["instrument_names"]) != instruments or not fit["system"]:
    raise ValueError(f"{mode}: system metadata differs")
  if records["DifferenceGmmSerialCorrelationResult"]["tests"] != fit["serial_correlation"]:
    raise ValueError("retained serial diagnostics differ from the fit")
  if options:
    if records["DifferenceGmmOveridResult"]["test"] != fit["overidentification"]:
      raise ValueError("retained overidentification differs from the fit")
  elif fit["overidentification"] is not None:
    raise ValueError("system first-step working weight produced an unsupported test")
  return fit


def main():
  parser = argparse.ArgumentParser(description=__doc__)
  parser.add_argument("tabdat", type=Path)
  parser.add_argument("output", type=Path)
  args = parser.parse_args()
  output = args.output.resolve()
  subprocess.run(["Rscript", str(HERE / "reference_system.R"), str(output)], check=True)
  fits = {mode: run(args.tabdat.resolve(), output, mode, options) for mode, options in MODES.items()}
  periods = tuple(range(1977, 1985))
  period_terms = TERMS + tuple(f"time[{period}]" for period in periods)
  period_instruments = INSTRUMENTS[:-2] + period_terms[2:] + INSTRUMENTS[-2:]
  period_fit = run(args.tabdat.resolve(), output, "timeeffects", "twostep robust timeeffects",
    period_instruments)
  largest = 0.0

  def close(value, reference, label):
    nonlocal largest
    expected = float(reference)
    if not math.isclose(value, expected, rel_tol=5e-9, abs_tol=5e-10):
      raise ValueError(f"{label}: native {value}, reference {expected}")
    largest = max(largest, abs(value - expected))

  fit_ref = read_rows(output / "system_modes.csv")
  covariance_ref = read_rows(output / "system_mode_covariance.csv")
  serial_ref = read_rows(output / "system_serial.csv")
  if len(fit_ref) != 6 or len(covariance_ref) != 12 or len(serial_ref) != 6:
    raise ValueError("unexpected independent fit, covariance or serial inventory")
  for ref in fit_ref:
    fit = fits[ref["mode"]]
    if tuple(coefficient["name"] for coefficient in fit["coefficients"]) != TERMS:
      raise ValueError("unexpected coefficient order")
    coefficient = fit["coefficients"][TERMS.index(ref["term"])]
    close(coefficient["value"], ref["estimate"], "coefficient")
    close(coefficient["standard_error"], ref["se"], "standard error")
  first_estimates = {ref["term"]: float(ref["estimate"]) for ref in fit_ref
    if ref["mode"] == "one_step_robust"}
  for ref in covariance_ref:
    fit = fits[ref["mode"]]
    value = fit["covariance"][TERMS.index(ref["row_term"])][TERMS.index(ref["column_term"])]
    close(value, ref["value"], "covariance")
  for ref in serial_ref:
    fit = fits[ref["mode"]]
    test = fit["serial_correlation"][int(ref["order"]) - 1]
    if test["order"] != int(ref["order"]) or test["pairs"] != int(ref["pairs"]):
      raise ValueError("exact difference residual pair count differs")
    close(test["statistic"], ref["statistic"], "serial statistic")
    close(test["p_value"], ref["p_value"], "serial p-value")

  reference_j, = read_rows(output / "system_overid.csv")
  reference_rows = read_rows(output / "system_equations.csv")
  reference_instruments = read_rows(output / "system_instruments.csv")
  source = read_rows(output / "empluk.csv")
  if len(reference_rows) != 1642 or len(reference_instruments) != 11494:
    raise ValueError("unexpected independent stacked-equation inventory")
  for mode, fit in fits.items():
    if mode != "one_step_robust":
      test = fit["overidentification"]
      if test["degrees_of_freedom"] != int(reference_j["df"]):
        raise ValueError("unexpected Hansen reference degrees of freedom")
      close(test["statistic"], reference_j["statistic"], "Hansen J")
      close(test["p_value"], reference_j["p_value"], "Hansen tail")
    equations = {(row["unit"], row["time"], kind): row
      for kind, rows in (("difference", fit["equations"]), ("level", fit["level_equations"]))
      for row in rows}
    if set(equations) != {(r["firm"], int(r["time"]), r["kind"]) for r in reference_rows}:
      raise ValueError(f"{mode}: retained equation keys differ")
    for ref in reference_rows:
      key = ref["firm"], int(ref["time"]), ref["kind"]
      row = equations[key]
      raw = source[row["source_row"] - 1]
      if (raw["firm"], int(raw["year"])) != key[:2]:
        raise ValueError("original source provenance differs")
      kind = ref["kind"]
      close(row[f"response_{kind}"], ref["outcome"], "equation outcome")
      close(row["design"][0], ref["lag_y"], "equation lag")
      close(row["design"][1], ref["wage"], "equation covariate")
      if mode != "one_step_robust":
        close(row[f"fitted_{kind}"], ref["fitted"], "fitted response")
        close(row["residual"], ref["residual"], "residual")
      else:
        fitted = first_estimates["L1.y"] * float(ref["lag_y"]) + first_estimates["wage"] * float(ref["wage"])
        close(row[f"fitted_{kind}"], fitted, "first-step fitted response")
        close(row["residual"], float(ref["outcome"]) - fitted, "first-step residual")
    for ref in reference_instruments:
      row = equations[ref["firm"], int(ref["time"]), ref["kind"]]
      close(row["instruments"][int(ref["column"]) - 1], ref["value"], "instrument")
    verify_predictions(fit, output / f"{mode}_predictions.csv", source)

  if tuple(period_fit["time_effect_periods"]) != periods or tuple(
      term["name"] for term in period_fit["coefficients"]) != period_terms:
    raise ValueError("system period coefficients differ")
  for ref in read_rows(output / "period_coefficients.csv"):
    index = period_terms.index(ref["term"])
    close(period_fit["one_step_coefficients"][index], ref["step_one"], "period fit step one")
    close(period_fit["coefficients"][index]["value"], ref["step_two"], "period fit step two")
  for ref in read_rows(output / "period_covariance.csv"):
    row = period_terms.index(ref["row_term"])
    column = period_terms.index(ref["column_term"])
    close(period_fit["covariance"][row][column], ref["value"], "period fit covariance")
  period_j, = read_rows(output / "period_overid.csv")
  test = period_fit["overidentification"]
  if test["degrees_of_freedom"] != int(period_j["df"]):
    raise ValueError("unexpected period fit Hansen degrees of freedom")
  close(test["statistic"], period_j["statistic"], "period fit Hansen J")
  close(test["p_value"], period_j["p_value"], "period fit Hansen tail")
  verify_predictions(period_fit, output / "timeeffects_predictions.csv", source)
  print(f"PASS: three system modes, 1642 keyed equations, 11494 instrument cells per mode, "
    f"eight period effects, max R difference {largest:.3g}")


if __name__ == "__main__":
  main()
