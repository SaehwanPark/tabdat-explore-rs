#!/usr/bin/env python3
"""Compare the P4 named snapshots and ordered predictions to dense Base R."""

import argparse
import hashlib
import json
import math
from pathlib import Path
from statistics import NormalDist

from check_native_independent_gee import SOURCE_FIELDS, SOURCE_SHA256, close, rows

N, G = 5320, 532
PARAMETERS = ("_cons", "lnwg")
NAMED_PARAMETERS = ("intercept", "lnwg")
METHODS = (
  ("independent", "ind", "gaussian_independent_gee", "working_gaussian_independent", "GaussianGeeResult"),
  ("exchangeable", "exch", "gaussian_exchangeable_gee", "working_gaussian_exchangeable", "GaussianGeeResult"),
  ("ar1", "ar1", "gaussian_ar1_gee", "working_gaussian_ar1", "Ar1GaussianGeeResult"),
  ("unstructured", "unstr", "gaussian_period_standardized_unstructured_gee", "working_gaussian_unstructured", "UnstructuredGaussianGeeResult"),
)


def reference_covariances(directory, kind, fit):
  if kind in ("independent", "unstructured"):
    entries = {(row["kind"], row["row"], row["column"]): float(row["value"]) for row in rows(directory / "covariance.csv")}
    assert len(entries) == 8
    return {
      key: [[entries[key, first, second] for second in PARAMETERS] for first in PARAMETERS]
      for key in ("working", "sandwich")
    }
  working = [[float(fit[f"working_covariance_{part}"]) for part in pair] for pair in (("aa", "ab"), ("ab", "bb"))]
  if kind == "exchangeable":
    sandwich = [[float(fit[f"unit_covariance_{part}"]) for part in pair] for pair in (("aa", "ab"), ("ab", "bb"))]
  else:
    influences = rows(directory / "unit_scores.csv")
    assert len(influences) == G
    influence_names = ("influence_intercept", "influence_slope")
    sandwich = [
      [math.fsum(float(row[first]) * float(row[second]) for row in influences) for second in influence_names]
      for first in influence_names
    ]
  return {"working": working, "sandwich": sandwich}


def standard_normal_p(z):
  return math.erfc(abs(z) / math.sqrt(2))


def check_inference(point, snapshot, beta, covariance, label):
  assert [c["name"] for c in point["coefficients"]] == list(PARAMETERS)
  assert [c["name"] for c in snapshot["coefficients"]] == list(NAMED_PARAMETERS)
  assert snapshot["covariance_parameter_names"] == list(NAMED_PARAMETERS)
  assert snapshot["covariance_matrix"] == point["covariance"]
  for i, (coefficient, saved) in enumerate(zip(point["coefficients"], snapshot["coefficients"])):
    for j, expected in enumerate(covariance[i]):
      close(point["covariance"][i][j], expected, f"{label}.covariance.{i}.{j}", 1e-11)
    se = math.sqrt(covariance[i][i])
    z = beta[i] / se
    for key, expected in [("value", beta[i]), ("standard_error", se), ("statistic", z), ("p_value", standard_normal_p(z))]:
      assert saved[key] == coefficient[key]
      close(coefficient[key], expected, f"{label}.{PARAMETERS[i]}.{key}")
    half_width = NormalDist().inv_cdf(0.975) * se
    close(coefficient["confidence_lower"], beta[i] - half_width, f"{label}.{PARAMETERS[i]}.lower")
    close(coefficient["confidence_upper"], beta[i] + half_width, f"{label}.{PARAMETERS[i]}.upper")
  z = beta[1] / math.sqrt(covariance[1][1])
  assert point["wald_df"] == 1
  close(point["wald_statistic"], z * z, f"{label}.wald_statistic")
  close(point["wald_p_value"], standard_normal_p(z), f"{label}.wald_p_value")


def main():
  parser = argparse.ArgumentParser()
  parser.add_argument("work", type=Path)
  parser.add_argument("reference", type=Path)
  parser.add_argument("mom", type=Path)
  args = parser.parse_args()
  source = args.mom.read_bytes()
  assert hashlib.sha256(source).hexdigest() == SOURCE_SHA256
  tokens = source.split()
  assert len(tokens) == N * len(SOURCE_FIELDS)
  raw = [list(map(float, tokens[i:i + len(SOURCE_FIELDS)])) for i in range(0, len(tokens), len(SOURCE_FIELDS))]
  labels = [str(int(row[SOURCE_FIELDS.index("id")])) for row in raw]
  sample = {"total_observations": N, "dropped_observations": 0}
  with (args.work / "output.jsonl").open() as stream:
    events = [json.loads(line) for line in stream]
  assert all(event["schema_version"] == 1 and "Error" not in event["result_type"] for event in events)
  fits = [event for event in events if event["result_type"].endswith("GaussianGeeResult")]
  assert [event["result_type"] for event in fits] == [method[-1] for method in METHODS]
  tables = [event["data"] for event in events if event["result_type"] == "EstimateTableResult"]
  assert len(tables) == 2
  for table, methods in zip(tables, (METHODS[:2], METHODS[2:])):
    assert table["parameter_names"] == list(NAMED_PARAMETERS)
    assert [model["name"] for model in table["models"]] == [f"{method[1]}_{suffix}" for method in methods for suffix in ("work", "raw")]
  snapshots = [model for table in tables for model in table["models"]]
  predictions = rows(args.work / "panel_gee_comparison_predictions.csv")
  assert len(predictions) == N
  for i, (actual, expected) in enumerate(zip(predictions, raw)):
    assert int(actual["source_row"]) == i + 1
    assert [float(actual[field]) for field in SOURCE_FIELDS] == expected

  for i, (kind, prefix, estimator, working_label, _) in enumerate(METHODS):
    point = fits[i]["data"]
    time_key = "year" if kind in ("ar1", "unstructured") else None
    assert point["sample"] == sample and point["group_count"] == G
    assert point["outcome"] == "lnhr" and point["predictors"] == ["lnwg"]
    if time_key:
      assert point["time_values"] == list(range(1979, 1989))
    directory = args.reference / kind
    [fit] = rows(directory / "fit.csv")
    beta = [float(fit["intercept"]), float(fit["slope"])]
    close(point["phi"], fit["scale"], f"{kind}.scale", 1e-11)
    covariances = reference_covariances(directory, kind, fit)
    for key, model, covariance_label in zip(("working", "sandwich"), snapshots[2*i:2*i+2], (working_label, "unit_sandwich_uncorrected")):
      assert model["estimator"] == estimator and model["covariance"] == covariance_label
      assert model["outcome"] == "lnhr" and model["predictors"] == ["lnwg"]
      assert model["reference_distribution"] == "asymptotic_standard_normal"
      assert model["panel"] == {"entity_variable": "id", "time_variable": time_key, "group_count": G, "intercept_convention": "population_mean_intercept"}
      assert model["cluster_variable"] == ("id" if key == "sandwich" else None)
      assert model["cluster_count"] == (G if key == "sandwich" else None)
      for field in ("log_likelihood", "r_squared", "inference_degrees_of_freedom", "df_residual"):
        assert model[field] is None
      assert model["observation_count"] == N
      assert model["sample"] == {**sample, "retained_indices": list(range(N)), "cluster_groups": labels, "weights": None}
      check_inference(point[key], model, beta, covariances[key], f"{kind}.{key}")

    r_predictions = rows(directory / "predictions.csv")
    assert len(r_predictions) == N
    expected_columns = ("gee_mean", "gee_residual") if kind in ("ar1", "exchangeable") else ("fitted_mean", "residual")
    for j, (actual, expected) in enumerate(zip(predictions, r_predictions), 1):
      assert int(expected["source_row"]) == j
      for column, reference_column in zip(("mean", "residual"), expected_columns):
        close(actual[f"{prefix}_{column}"], expected[reference_column], f"{kind}.prediction.{j}.{column}", 1e-10)
  print(f"PASS: 8 named snapshots and full covariance matrices, {8*N:,} R prediction values and {len(SOURCE_FIELDS)*N:,} source values")


if __name__ == "__main__":
  main()
