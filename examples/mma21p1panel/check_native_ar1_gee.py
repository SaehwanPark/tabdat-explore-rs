#!/usr/bin/env python3
"""Audit the native AR(1) CLI against the independently solved dense R fit."""

import argparse
import hashlib
import json
import math
from pathlib import Path
from statistics import NormalDist

from check_native_independent_gee import SOURCE_FIELDS, SOURCE_SHA256, close, rows

PARAMETERS = ("_cons", "lnwg")
INFLUENCES = ("influence_intercept", "influence_slope")


def check_inference(fit, reference, scores):
  working = [
    [float(reference[f"working_covariance_{key}"]) for key in keys]
    for keys in (("aa", "ab"), ("ab", "bb"))
  ]
  raw = [
    [math.fsum(float(score[i]) * float(score[j]) for score in scores) for j in INFLUENCES]
    for i in INFLUENCES
  ]
  beta = [float(reference[key]) for key in ("intercept", "slope")]
  normal95 = NormalDist().inv_cdf(0.975)
  for kind, matrix in (("working", working), ("sandwich", raw)):
    report = fit[kind]
    assert [coef["name"] for coef in report["coefficients"]] == list(PARAMETERS)
    for i, coefficient in enumerate(report["coefficients"]):
      for j, value in enumerate(matrix[i]):
        close(report["covariance"][i][j], value, f"{kind}.covariance.{i}.{j}", 1e-11)
      se = math.sqrt(matrix[i][i])
      z = beta[i] / se
      expected = {
        "value": beta[i],
        "standard_error": se,
        "statistic": z,
        "p_value": math.erfc(abs(z) / math.sqrt(2.0)),
        "confidence_lower": beta[i] - normal95 * se,
        "confidence_upper": beta[i] + normal95 * se,
      }
      for field, value in expected.items():
        close(coefficient[field], value, f"{kind}.{PARAMETERS[i]}.{field}")
    slope_z = beta[1] / math.sqrt(matrix[1][1])
    assert report["wald_df"] == 1
    close(report["wald_statistic"], slope_z ** 2, f"{kind}.wald_statistic")
    close(report["wald_p_value"], math.erfc(abs(slope_z) / math.sqrt(2.0)), f"{kind}.wald_p_value")


def main():
  parser = argparse.ArgumentParser()
  parser.add_argument("work", type=Path)
  parser.add_argument("reference", type=Path)
  parser.add_argument("mom", type=Path)
  parser.add_argument("--synthetic", choices=("positive", "negative"))
  args = parser.parse_args()

  raw = args.mom.read_bytes()
  if args.synthetic is None:
    assert hashlib.sha256(raw).hexdigest() == SOURCE_SHA256
  groups = 532 if args.synthetic is None else 32
  n = groups * 10
  source = raw.split()
  assert len(source) == n * len(SOURCE_FIELDS)
  with (args.work / "output.jsonl").open() as stream:
    events = [json.loads(line) for line in stream]
  assert all(event["schema_version"] == 1 for event in events)
  assert [event["result_type"] for event in events] == [
    "LoadResult", "IsidResult", "IsidResult", "Ar1GaussianGeeResult",
    "PredictionResult", "PredictionResult", "EstimateStoreResult",
    "EstimateStoreResult", "EstimateTableResult", "ExportResult",
  ]
  fit = events[3]["data"]
  assert fit["estimator"] == "gaussian_identity_ar1_gee"
  assert fit["correlation"] == "balanced_ar1_adjacent_pair_pearson"
  assert fit["scale"] == "pearson_rss_over_n" and fit["covariance_correction"] == 1.0
  assert fit["sandwich_covariance"] == "uncorrected_panel_cluster_sandwich"
  assert fit["reference_distribution"] == "asymptotic_standard_normal"
  assert fit["sample"] == {"total_observations": n, "dropped_observations": 0}
  assert (fit["observation_count"], fit["group_count"], fit["period_count"]) == (n, groups, 10)
  assert fit["adjacent_pair_count"] == groups * 9
  assert fit["time_values"] == list(range(1979, 1989))
  assert fit["converged"] and 1 <= fit["iterations"] <= 100
  assert 0 <= fit["max_abs_scaled_score"] <= 1e-10
  assert "fitted_means" not in fit
  [reference] = rows(args.reference / "fit.csv")
  assert (int(reference["observations"]), int(reference["people"])) == (n, groups)
  rho = float(reference["working_correlation"])
  close(fit["rho"], rho, "rho", 1e-11)
  close(fit["phi"], reference["scale"], "scale", 1e-12)
  if args.synthetic == "positive":
    assert rho > 0
  elif args.synthetic == "negative":
    assert rho < 0
  assert len(fit["correlation_matrix"]) == 10
  for i, row in enumerate(fit["correlation_matrix"]):
    assert len(row) == 10 and row[i] == 1
    for j, entry in enumerate(row):
      close(entry, rho ** abs(i - j), f"R.{i}.{j}", 1e-11)
  scores = rows(args.reference / "unit_scores.csv")
  assert len(scores) == groups
  check_inference(fit, reference, scores)

  actual = rows(args.work / "native_ar1_gee_predictions.csv")
  expected = rows(args.reference / "predictions.csv")
  assert len(actual) == len(expected) == n
  for index, (left, right) in enumerate(zip(actual, expected)):
    assert int(left["source_row"]) == int(right["source_row"]) == index + 1
    for offset, field in enumerate(SOURCE_FIELDS):
      assert float(left[field]) == float(right[field]) == float(source[index * len(SOURCE_FIELDS) + offset])
    close(left["native_ar1_mean"], right["gee_mean"], f"row[{index}].mean", 1e-10)
    close(left["native_ar1_residual"], right["gee_residual"], f"row[{index}].residual", 1e-10)

  table = events[8]["data"]
  assert table["parameter_names"] == ["intercept", "lnwg"]
  assert [model["name"] for model in table["models"]] == ["p4_ar1_working", "p4_ar1_sandwich"]
  for model, kind, label in zip(table["models"], ("working", "sandwich"), ("working_gaussian_ar1", "unit_sandwich_uncorrected")):
    assert model["estimator"] == "gaussian_ar1_gee" and model["covariance"] == label
    assert model["covariance_matrix"] == fit[kind]["covariance"]
    assert model["covariance_parameter_names"] == table["parameter_names"]
    assert model["panel"]["time_variable"] == "year" and model["panel"]["group_count"] == groups
    assert model["inference_degrees_of_freedom"] is None
    assert model["sample"]["retained_indices"] == list(range(n))
    assert model["sample"]["cluster_groups"] == [str(int(float(row["id"]))) for row in actual]
    for index, (left, right) in enumerate(zip(model["coefficients"], fit[kind]["coefficients"])):
      assert left["name"] == table["parameter_names"][index]
      assert all(left[key] == right[key] for key in ("value", "standard_error", "statistic", "p_value"))
  print(f"{args.synthetic or 'MOM'}: {n:,} ordered source/prediction rows, {groups} groups, 100 R entries, 8 covariance entries, 28 inference quantities and both named snapshots match; rho={rho:.11g}")


if __name__ == "__main__":
  main()
