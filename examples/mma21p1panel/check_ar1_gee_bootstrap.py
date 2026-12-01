#!/usr/bin/env python3
"""Audit the native AR(1) whole-person bootstrap against dense Base R."""

import argparse
import hashlib
import importlib.util
import json
import math
from pathlib import Path

from check_native_independent_gee import SOURCE_FIELDS, SOURCE_SHA256, close, rows

PARAMETERS = ("_cons", "lnwg")


def check_replicates(report, reference, groups):
  oracle_path = Path(__file__).resolve().parents[2] / "crates/tabdat-stats/tests/fixtures/bootstrap/draws.py"
  spec = importlib.util.spec_from_file_location("bootstrap_draws", oracle_path)
  oracle = importlib.util.module_from_spec(spec)
  spec.loader.exec_module(oracle)
  expected_draws = list(oracle.draws(10001, groups, 500))
  assert report["replicate_cluster_indices"] == expected_draws

  reference_rows = rows(reference / "replicates.csv")
  assert len(reference_rows) == 500
  for key in ("replicate_coefficients", "replicate_rhos", "replicate_phis"):
    assert len(report[key]) == 500
  max_error = 0.0
  for i, expected in enumerate(reference_rows):
    assert int(expected["replication"]) == i + 1
    beta = report["replicate_coefficients"][i]
    assert len(beta) == 2
    values = (beta[0], beta[1], report["replicate_rhos"][i], report["replicate_phis"][i])
    for actual, key in zip(values, ("intercept", "slope", "rho", "phi")):
      close(actual, expected[key], f"replicate {i + 1} {key}", 1e-10)
      max_error = max(max_error, abs(float(actual) - float(expected[key])))
  return max_error


def check_summary(report, point_fit, reference):
  [expected_fit] = rows(reference / "fit.csv")
  for key in ("rho", "phi"):
    close(report[f"original_{key}"], expected_fit[key], f"original.{key}", 1e-11)
    close(report[f"original_{key}"], point_fit[key], f"retained.{key}", 1e-11)
  assert [coef["name"] for coef in report["coefficients"]] == list(PARAMETERS)
  assert report["covariance_parameter_names"] == list(PARAMETERS)
  expected_summary = rows(reference / "coefficients.csv")
  assert [coef["parameter"] for coef in expected_summary] == list(PARAMETERS)
  for i, (actual, expected) in enumerate(zip(report["coefficients"], expected_summary)):
    close(actual["estimate"], point_fit["working"]["coefficients"][i]["value"], f"retained.{PARAMETERS[i]}", 1e-11)
    for key in ("estimate", "bootstrap_mean", "bias", "standard_error", "ci_lower", "ci_upper"):
      close(actual[key], expected[key], f"summary.{PARAMETERS[i]}.{key}", 1e-10)
  expected_covariance = {(row["row"], row["column"]): row["value"] for row in rows(reference / "covariance.csv")}
  assert len(expected_covariance) == 4
  for i, first in enumerate(PARAMETERS):
    for j, second in enumerate(PARAMETERS):
      actual = report["covariance_matrix"][i][j]
      close(actual, expected_covariance[first, second], f"covariance.{first}.{second}", 1e-11)
      empirical = math.fsum(
        (beta[i] - report["coefficients"][i]["bootstrap_mean"])
        * (beta[j] - report["coefficients"][j]["bootstrap_mean"])
        for beta in report["replicate_coefficients"]
      ) / 499
      close(actual, empirical, f"empirical_covariance.{first}.{second}", 1e-13)


def check_predictions(work, reference, source):
  actual_rows = rows(work / "ar1_gee_bootstrap_predictions.csv")
  reference_rows = rows(reference / "predictions.csv")
  n = len(source) // len(SOURCE_FIELDS)
  assert len(actual_rows) == len(reference_rows) == n
  for index, (actual, expected) in enumerate(zip(actual_rows, reference_rows)):
    assert int(actual["source_row"]) == int(expected["source_row"]) == index + 1
    for offset, field in enumerate(SOURCE_FIELDS):
      assert float(actual[field]) == float(expected[field]) == float(source[index * len(SOURCE_FIELDS) + offset])
    close(actual["native_ar1_boot_mean"], expected["ar1_mean"], f"prediction {index + 1} mean", 1e-10)
    close(actual["native_ar1_boot_residual"], expected["ar1_residual"], f"prediction {index + 1} residual", 1e-10)


def main():
  parser = argparse.ArgumentParser()
  parser.add_argument("work", type=Path)
  parser.add_argument("reference", type=Path)
  parser.add_argument("mom", type=Path)
  parser.add_argument("--synthetic", action="store_true")
  args = parser.parse_args()
  raw = args.mom.read_bytes()
  if not args.synthetic:
    assert hashlib.sha256(raw).hexdigest() == SOURCE_SHA256
  source = raw.split()
  n = len(source) // len(SOURCE_FIELDS)
  groups = 32 if args.synthetic else 532
  assert len(source) == n * len(SOURCE_FIELDS) and n == 10 * groups
  ids = dict.fromkeys(str(int(float(token))) for token in source[SOURCE_FIELDS.index("id")::len(SOURCE_FIELDS)])
  assert len(ids) == groups
  with (args.work / "output.jsonl").open() as stream:
    events = [json.loads(line) for line in stream]
  assert all(event["schema_version"] == 1 for event in events)
  assert [event["result_type"] for event in events] == [
    "LoadResult", "IsidResult", "IsidResult", "Ar1GaussianGeeResult",
    "Ar1GaussianGeeBootstrapResult", "PredictionResult", "PredictionResult", "ExportResult",
  ]
  point_fit = events[3]["data"]
  report = events[4]["data"]
  expected_metadata = {
    "estimator": "cluster_pairs_bootstrap_gaussian_ar1_gee",
    "outcome": "lnhr", "predictors": ["lnwg"], "entity_variable": "id", "time_variable": "year",
    "replications": 500, "seed": "10001", "rng": "xoshiro256++/splitmix64/u64-rejection-v1",
    "cluster_order": "first_seen_complete_case", "cluster_index_base": 0, "confidence_level": 0.95,
    "interval_method": "type7_percentile_95", "covariance_convention": "whole_cluster_pairs_b_minus_1",
    "cluster_count": groups, "observation_count": n,
    "sample": {"total_observations": n, "dropped_observations": 0},
    "cluster_labels": list(ids), "cluster_sizes": [10] * groups, "time_values": list(range(1979, 1989)),
  }
  for key, value in expected_metadata.items():
    assert report[key] == value, key
  max_error = check_replicates(report, args.reference, groups)
  check_summary(report, point_fit, args.reference)
  check_predictions(args.work, args.reference, source)
  print(f"PASS: {500*groups:,} exact RNG draw indices, 2,000 values from 500 dense R refits (max abs error {max_error:.3g}), full summary/covariance and {n:,} ordered source/prediction rows")


if __name__ == "__main__":
  main()
