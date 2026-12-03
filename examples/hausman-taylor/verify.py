#!/usr/bin/env python3
"""Compare a native balanced Hausman–Taylor fit with a dense R reference."""

import argparse
import csv
import json
import math
from pathlib import Path
import subprocess

HERE = Path(__file__).resolve().parent
COMMAND = ("xtreg lwage wks south smsa married exp exp2 bluecol ind union sex black ed, "
  "id(unit) time(period) ht correlated(wks married exp exp2 union ed)")
TIME_INVARIANT = {"sex", "black", "ed"}
CORRELATED = {"wks", "married", "exp", "exp2", "union", "ed"}


def rows(path):
  with path.open(newline="") as stream:
    return list(csv.DictReader(stream))


def main():
  parser = argparse.ArgumentParser(description=__doc__)
  parser.add_argument("tabdat", type=Path)
  parser.add_argument("output", type=Path)
  args = parser.parse_args()
  output = args.output.resolve()
  subprocess.run(["Rscript", str(HERE / "reference.R"), str(output)], check=True)
  result = subprocess.run([str(args.tabdat.resolve()), "--json", "-c", "use wages.csv", "-c",
    COMMAND, "-c", "estat overid", "-c", "predict xb, xb", "-c", "predict error, residuals",
    "-c", "export predictions.csv"], cwd=output, capture_output=True, text=True)
  if result.returncode:
    raise RuntimeError(result.stderr or result.stdout)
  (output / "native.jsonl").write_text(result.stdout)
  records = {entry["result_type"]: entry["data"] for entry in map(json.loads, result.stdout.splitlines())}
  fit = records["HausmanTaylorResult"]
  metadata, = rows(output / "fit.csv")
  n = int(metadata["n"])
  if (fit["group_count"], fit["group_size"], fit["residual_df"], len(fit["instrument_names"])) != tuple(
      int(metadata[field]) for field in ("groups", "periods", "residual_df", "instruments")):
    raise ValueError("the native panel, model or instrument dimensions differ")
  if fit["sample"]["retained_indices"] != list(range(n)) or fit["sample"]["dropped_observations"]:
    raise ValueError("retained source rows differ")
  for role in fit["predictor_roles"]:
    name = role["name"]
    if role["varies_within_unit"] == (name in TIME_INVARIANT) or (
        role["correlated_with_unit_effect"] != (name in CORRELATED)):
      raise ValueError(f"incorrect panel role for {name}")
  largest_delta = 0.0

  def close(actual, reference, label):
    nonlocal largest_delta
    reference = float(reference)
    if not math.isclose(actual, reference, rel_tol=1e-8, abs_tol=2e-10):
      raise ValueError(f"{label}: native {actual}, R {reference}")
    largest_delta = max(largest_delta, abs(actual - reference))

  for name in ("theta", "sigma_e_squared", "sigma_u_squared"):
    close(fit[name], metadata[name], name)
  test = fit["overidentification"]
  kept_test = records["SarganResult"]
  if test["degrees_of_freedom"] != int(metadata["sargan_df"]):
    raise ValueError("Sargan degrees of freedom differ")
  for field, reference in (("statistic", "sargan"), ("p_value", "sargan_p")):
    close(test[field], metadata[reference], field)
    close(kept_test[field], test[field], f"retained {field}")

  estimates = rows(output / "estimates.csv")
  terms = [estimate["term"] for estimate in estimates]
  if [term["name"] for term in fit["coefficients"]] != terms or fit["covariance"]["parameter_names"] != terms:
    raise ValueError("coefficient or covariance order differs")
  for native, expected in zip(fit["coefficients"], estimates, strict=True):
    for field, reference in (("value", "estimate"), ("standard_error", "se"),
        ("statistic", "z"), ("p_value", "p")):
      close(native[field], expected[reference], f"{native['name']} {field}")
  covariance = rows(output / "covariance.csv")
  if len(covariance) != len(terms) ** 2:
    raise ValueError("R covariance inventory differs")
  for row in covariance:
    i, j = (terms.index(row[field]) for field in ("row_term", "column_term"))
    close(fit["covariance"]["matrix"][i][j], row["value"], "parameter covariance")

  for index, (reference, prediction) in enumerate(zip(
      rows(output / "rows.csv"), rows(output / "predictions.csv"), strict=True)):
    if int(reference["source_row"]) != index + 1 or (
        reference["unit"], reference["period"]) != (prediction["unit"], prediction["period"]):
      raise ValueError("source order differs")
    for field in ("fitted_level", "residual_level", "fitted_transformed", "residual_transformed"):
      close(fit[field][index], reference[field], field)
    close(float(prediction["xb"]), reference["fitted_level"], "population prediction")
    close(float(prediction["error"]), reference["residual_level"], "population residual")
  print(f"PASS: {n} source-ordered observations, {len(terms)} coefficients, "
    f"{len(covariance)} covariance entries, max R difference {largest_delta:.3g}")


if __name__ == "__main__":
  main()
