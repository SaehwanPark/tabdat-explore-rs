"""Compare the Vietnam DTA replay to an independent R GLM and score derivative."""

import csv
import json
import math
from collections import Counter
from statistics import mean, stdev

count = Counter()
maximum = Counter()


def read(name, n=761):
  with open(name, encoding="utf-8", newline="") as file:
    rows = list(csv.DictReader(file))
  assert len(rows) == n, (name, len(rows))
  return rows


def check(group, got, want, tol):
  a, b = float(got), float(want)
  diff = abs(a - b)
  assert math.isfinite(a) and math.isfinite(b) and diff <= tol * (1 + abs(b)), (
    group, got, want, diff
  )
  count[group] += 1
  maximum[group] = max(maximum[group], diff)


with open("fractional.jsonl", encoding="utf-8") as file:
  events = [json.loads(line) for line in file]
assert len(events) == 40 and all("error" not in e for e in events)
assert events[0]["data"]["dataset"]["row_count"] == 27766
cells = read("fractional_cells.csv")
projected = read("fractional_predictions.csv")
for i, ref in enumerate(read("reference_cells.csv")):
  for name, want in ref.items():
    # Exact keys, sizes and counts. R writes 15 significant decimal digits.
    tol = 3e-15 if name in {"share", "mean_age", "mean_lnhhinc"} else 0
    check("cells", cells[i][name], want, tol)
    assert cells[i][name] == projected[i][name], (i, name)
assert sum(int(row["n"]) for row in cells) == 27765
assert sum(int(row["visitors"]) for row in cells) == 7097

names = ["intercept", "sex_code", "insured", "mean_age", "mean_lnhhinc"]
for link, offset in (("logit", 5), ("probit", 22)):
  for mode, index in (("robust", offset), ("cluster", offset + 4)):
    key = f"{link}_{mode}"
    assert events[index]["result_type"] == "FractionalRegressionResult"
    fit = events[index]["data"]
    assert fit["link"] == link and fit["estimator"] == "fracreg"
    assert fit["outcome"] == "share" and fit["predictors"] == names[1:]
    assert fit["include_intercept"] and fit["weighting"] == "equal_rows"
    assert fit["observation_count"] == 761
    assert fit["sample"] == {"total_observations": 761, "dropped_observations": 0}
    assert fit["zero_count"] == 87 and fit["one_count"] == 6
    if mode == "cluster":
      assert fit["cluster"] == {"variable": "commune", "group_count": 194}
      assert fit["covariance"] == "cluster_sandwich_g_over_g_minus_1"
    else:
      assert fit["cluster"] is None
      assert fit["covariance"] == "robust_sandwich_n_over_n_minus_1"
    assert fit["bread"] == "inverse_observed_information"
    assert fit["reference_distribution"] == "asymptotic_standard_normal"
    assert fit["confidence_level"] == 95
    assert fit["converged"] and max(fit["max_abs_scaled_score"],
                                     fit["max_abs_scaled_newton_step"]) <= 1e-10
    wald = fit["omnibus_wald"]
    assert wald["degrees_of_freedom"] == 4
    assert wald["reference_distribution"] == "asymptotic_chi_square"
    fields = ["response_mean", "quasi_log_likelihood",
              "null_quasi_log_likelihood", "mean_squared_error"]
    values = [fit[k] for k in fields] + [wald["statistic"], wald["p_value"]]
    for value, ref in zip(values, read(f"ref_{key}_metrics.csv", 6), strict=True):
      check("fit", value, ref["x"], 2e-10)
    assert [c["name"] for c in fit["coefficients"]] == names
    reference = read(f"ref_{key}_inference.csv", 5)
    for row, ref in zip(fit["coefficients"], reference, strict=True):
      assert set(ref) == set(row) - {"name"}
      for field in ref:
        check("fit", row[field], ref[field], 2e-10)
    for row, ref in zip(fit["covariance_matrix"], read(f"ref_{key}_covariance.csv", 5), strict=True):
      assert list(ref) == ["_cons", *names[1:]]
      for a, b in zip(row, ref.values(), strict=True):
        check("fit", a, b, 2e-10)
    for row, ref in zip(projected, read(f"ref_{key}_predictions.csv"), strict=True):
      for name, column in [("xb", "xb"), ("mean", "mean"), ("se", "se"),
                           ("lo", "mean_lower"), ("hi", "mean_upper")]:
        check("projection", row[f"{key}_{column}"], ref[name], 2e-11)
      lo, p, hi = (float(row[f"{key}_{field}"]) for field in ("mean_lower", "mean", "mean_upper"))
      assert 0 < lo < p < hi < 1
  contrasts = read(f"ref_{link}_contrast.csv")
  summary = events[offset + 15]["data"]["rows"]
  for field, stats in zip(["off", "on", "change"], summary, strict=True):
    column = f"{link}_{field}"
    assert stats["variable"] == column and stats["count"] == 761
    values = [float(c[field]) for c in contrasts]
    for row, want in zip(projected, values, strict=True):
      check("contrast", row[column], want, 2e-12)
    for name, fn in [("mean", mean), ("minimum", min), ("maximum", max), ("std_dev", stdev)]:
      check("summary", stats[name], fn(values), 2e-12)
assert count == {"cells": 6088, "fit": 244, "projection": 15220, "contrast": 4566, "summary": 24}
for key in count:
  print(f"{key}: {count[key]}, max abs error {maximum[key]:.4g}")
