#!/usr/bin/env python3
"""Verify common period effects against R/plm's differenced time basis."""

import argparse
import json
import math
from pathlib import Path
import subprocess

from verify import read_rows, verify_predictions


HERE = Path(__file__).resolve().parent


def main():
  parser = argparse.ArgumentParser(description=__doc__)
  parser.add_argument("tabdat", type=Path)
  parser.add_argument("output", type=Path)
  args = parser.parse_args()
  tabdat, output = args.tabdat.resolve(), args.output.resolve()
  subprocess.run(["Rscript", str(HERE / "reference_periods.R"), str(output)], check=True)
  result = subprocess.run([str(tabdat), "--json", "-c", "use empluk.csv", "-c",
    "xtabond y wage, id(firm) time(year) maxlag(5) collapse timeeffects twostep robust",
    "-c", "estat abond", "-c", "predict fitted_change, xb",
    "-c", "predict difference_residual, residuals", "-c", "export period_predictions.csv"],
    cwd=output, capture_output=True, text=True)
  if result.returncode:
    raise RuntimeError(result.stderr or result.stdout)
  (output / "native.jsonl").write_text(result.stdout)
  reports = {r["result_type"]: r["data"] for r in map(json.loads, result.stdout.splitlines())}
  fit = reports["DifferenceGmmResult"]
  periods = list(range(1978, 1985))
  if (fit["candidate_rows"], fit["retained_units"], len(fit["equations"])) != (1031, 140, 751):
    raise ValueError("unexpected panel sample counts")
  if fit["time_effect_periods"] != periods:
    raise ValueError("unexpected period-effect support")
  instruments = [f"L{lag}.y" for lag in range(2, 6)] + ["D.wage"] + [f"D.time[{t}]" for t in periods]
  if fit["instrument_names"] != instruments:
    raise ValueError("unexpected instrument order")
  terms = ["L1.y", "wage"] + instruments[5:]
  largest = 0.0

  def close(value, reference, label):
    nonlocal largest
    expected = float(reference)
    if not math.isclose(value, expected, rel_tol=5e-9, abs_tol=5e-10):
      raise ValueError(f"{label}: native {value}, R {expected}")
    largest = max(largest, abs(value - expected))

  for coefficient, ref, term in zip(fit["coefficients"], read_rows(output / "period_fits.csv"), terms, strict=True):
    if coefficient["name"] != ref["term"] or term != ref["term"]:
      raise ValueError("coefficient names differ")
    close(coefficient["value"], ref["estimate"], term)
    close(coefficient["standard_error"], ref["se"], f"{term} SE")
  covariance = read_rows(output / "period_covariance.csv")
  if len(covariance) != len(terms)**2:
    raise ValueError("covariance inventory differs")
  for ref in covariance:
    value = fit["covariance"][terms.index(ref["row_term"])][terms.index(ref["column_term"])]
    close(value, ref["value"], "covariance")
  equations = {(row["unit"], row["time"]): row for row in fit["equations"]}
  for ref in read_rows(output / "period_equations.csv"):
    equation = equations.pop((ref["firm"], int(ref["year"])))
    flags = [float(t == equation["time"]) for t in periods]
    if equation["design"][2:] != flags or equation["instruments"][5:] != flags:
      raise ValueError("the period indicators differ from exact named periods")
    close(equation["fitted_difference"], ref["fitted"], "fitted change")
    close(equation["residual"], ref["residual"], "residual")
  if equations:
    raise ValueError("R equation set differs")
  for ref in read_rows(output / "period_diagnostics.csv"):
    kind = ref["kind"]
    test = fit["overidentification"] if kind == "hansen" else fit["serial_correlation"][int(kind[-1]) - 1]
    close(test["statistic"], ref["statistic"], kind)
    close(test["p_value"], ref["p_value"], f"{kind} p-value")
  retained = reports["DifferenceGmmSerialCorrelationResult"]
  if retained["tests"] != fit["serial_correlation"]:
    raise ValueError("retained diagnostic differs")
  verify_predictions(fit, output / "period_predictions.csv", read_rows(output / "empluk.csv"))
  print(f"PASS: seven period effects, 751 keyed equations, max R difference {largest:.3g}")


if __name__ == "__main__":
  main()
