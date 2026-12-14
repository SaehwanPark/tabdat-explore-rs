"""Compare exported sureg models with independent dense R fits and Stata example 2."""

import csv
import hashlib
import json
import math
from pathlib import Path
import sys


def rows(path):
  with Path(path).open(encoding="utf-8", newline="") as stream:
    return list(csv.DictReader(stream))


def close(actual, target, probability=False):
  expected = float(target)
  assert math.isfinite(actual) and math.isfinite(expected), (actual, target)
  if probability:
    assert 0 <= actual <= 1 and math.isclose(actual, expected, rel_tol=1e-8), (actual, expected)
  error = abs(actual - expected) / (1 + abs(expected))
  assert error <= 3e-11, (actual, expected, error)
  return error


def printed(actual, target):
  digits = len(target.split(".")[1])
  assert abs(actual - float(target)) <= 0.5 * 10**-digits, (actual, target)


def manual(fit):
  # Stata sureg manual, example 2. Use TabDat's order with intercept first.
  coefficients = [
    "3904.336 1966.521 1.99 0.047 50.0263 7758.645",
    "3058.25 685.7357 4.46 0.000 1714.233 4402.267",
    "-104.9591 58.47209 -1.80 0.073 -219.5623 9.644042",
    "18.18098 4.286372 4.24 0.000 9.779842 26.58211",
    "-2753.064 303.9336 -9.06 0.000 -3348.763 -2157.365",
    "-147.3481 75.44314 -1.95 0.051 -295.2139 .517755",
    "30.94905 1.539895 20.10 0.000 27.93091 33.96718",
  ]
  for i, line in enumerate(coefficients):
    term = fit["coefficients"][i]
    values = [term[key] for key in ("value", "standard_error", "statistic", "p_value")]
    values.extend([fit["lower"][i], fit["upper"][i]])
    for actual, target in zip(values, line.split(), strict=True):
      printed(actual, target)
  for eq, line in zip(fit["equations"], [
    "2165.321 0.4537 49.64 0.0000", "245.2916 0.8990 661.84 0.0000",
  ], strict=True):
    for key, target in zip(("rmse", "r_squared", "chi2", "p_value"), line.split(), strict=True):
      printed(eq[key], target)
  printed(fit["residual_correlation"][1][0], "0.3285")
  printed(fit["independence_chi2"], "7.984")
  printed(fit["independence_p_value"], "0.0047")
  print("Stata manual: 53 printed comparisons passed")


def compare(root, key, n, equations):
  with (root / f"{key}.json").open(encoding="utf-8") as stream:
    records = [json.loads(line) for line in stream]
  assert all(r["schema_version"] == 1 and "error" not in r for r in records)
  kinds = ["LoadResult", "SuregResult", "LincomResult", "TestResult"] + ["PredictionResult"] * 6
  if key == "paired":
    kinds.insert(6, "DropResult")
  else:
    kinds.append("KeepResult")
  assert [r["result_type"] for r in records] == kinds + ["ExportResult"]
  fit, contrast, test = [r["data"] for r in records[1:4]]
  assert fit["estimator"] == "one_step_feasible_gls" and fit["corr"]
  assert fit["ci_distribution"] == "standard_normal" and fit["ci_level"] == 95
  assert fit["observation_count"] == n == fit["covariance_divisor"]
  assert fit["sample"]["retained_indices"] == list(range(n))
  assert fit["sample"]["total_observations"] == n and fit["sample"]["dropped_observations"] == 0
  assert fit["residual_source"] == "initial_ols"
  assert records[-1]["data"]["dataset"]["row_count"] == n
  names = [f"{y}__{x}" for y, xs in equations for x in ["intercept", *xs]]
  p = len(names)
  assert names == fit["parameter_names"] == [t["name"] for t in fit["coefficients"]]
  assert len(fit["lower"]) == len(fit["upper"]) == len(fit["covariance_matrix"]) == p
  terms = rows(f"{key}_coef.csv")
  assert len(terms) == p
  errors = []
  for i, ref in enumerate(terms):
    term = fit["coefficients"][i]
    for field, col in [("value", "value"), ("standard_error", "se"),
                       ("statistic", "z"), ("p_value", "p")]:
      errors.append(close(term[field], ref[col], col == "p"))
    for field in ("lower", "upper"):
      errors.append(close(fit[field][i], ref[field]))
    assert len(fit["covariance_matrix"][i]) == p
    for j, value in enumerate(fit["covariance_matrix"][i]):
      errors.append(close(value, ref[f"X{j+1}"]))
  start = 0
  for eq, (y, xs), ref in zip(fit["equations"], equations, rows(f"{key}_equations.csv"), strict=True):
    assert eq["outcome"] == y and eq["predictors"] == xs and eq["parameter_start"] == start
    assert eq["df"] == len(xs) == int(ref["df"])
    start += 1 + len(xs)
    for field, col in [("rmse", "rmse"), ("r_squared", "r2"), ("chi2", "chi2"), ("p_value", "p")]:
      errors.append(close(eq[field], ref[col], col == "p"))
  for field, file in [("residual_covariance", "sigma"), ("residual_correlation", "correlation")]:
    assert len(fit[field]) == len(equations)
    for line, ref in zip(fit[field], rows(f"{key}_{file}.csv"), strict=True):
      assert len(line) == len(equations)
      for j, value in enumerate(line):
        errors.append(close(value, ref[f"V{j+1}"]))
  ref, = rows(f"{key}_tests.csv")
  assert int(ref["n"]) == n and fit["independence_df"] == int(ref["df"]) == 1
  assert test["df"] == 2 and test["is_chi2"] and test["df_residual"] is None
  assert contrast["df_residual"] is None
  for obj, field, col in [
    (fit, "independence_chi2", "lm"), (fit, "independence_p_value", "lmp"),
    (contrast, "estimate", "lc"), (contrast, "standard_error", "lcse"),
    (contrast, "p_value", "lp"), (test, "statistic", "joint"), (test, "p_value", "jp"),
  ]:
    errors.append(close(obj[field], ref[col], col in ("lmp", "lp", "jp")))
  predictions = rows(root / f"{key}_native.csv")
  assert len(predictions) == n
  count = 0
  for i, (line, ref) in enumerate(zip(predictions, rows(f"{key}_predictions.csv"), strict=True), 1):
    assert int(ref["row"]) == i
    if key == "paired":
      assert int(line["row"]) == i
    for name, value in ref.items():
      if name != "row":
        errors.append(close(float(line[name]), value))
        count += 1
  assert count == n * 10
  if key == "auto":
    manual(fit)
  print(f"{key}: {n} observations, {len(errors)} comparisons, including "
        f"{p*p} covariance entries and {count} predictions, max scaled error {max(errors):.3g}")


if __name__ == "__main__":
  if not __debug__:
    raise RuntimeError("Run without -O so the reference assertions are active")
  root = Path(sys.argv[1] if len(sys.argv) > 1 else ".")
  signature = hashlib.sha256(Path("auto.dta").read_bytes()).hexdigest()
  assert signature == "32254db8bef87c718d787dc77e9450bc54d743dfc70da78e9f92df489aa86fd1"
  compare(root, "auto", 74, [("price", ["foreign", "mpg", "displacement"]),
                             ("weight", ["foreign", "length"])])
  compare(root, "paired", 1000, [("y1", ["x1"]), ("y2", ["x2"])])
