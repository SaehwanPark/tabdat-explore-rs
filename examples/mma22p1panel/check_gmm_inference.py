"""Check both Chapter 22 GMM postestimation runs against base R SVD results."""
import csv
import json
import math
from pathlib import Path


def read(file):
  with open(file, newline="") as src:
    return list(csv.DictReader(src))


def check(i, key, q):
  out = [json.loads(line) for line in Path("profiles.jsonl").read_text().splitlines()]

  def get(result):
    a, b = [v["data"] for v in out if v["result_type"] == result]
    return (a, b)[i]

  errors = []

  def near(label, actual, expected):
    x, y = float(actual), float(expected)
    error = abs(x-y)/(1+abs(y))
    if not math.isfinite(error) or error > 1e-9:
      raise ValueError((key, label, actual, expected))
    errors.append(error)

  model = get("ClusterGmmResult")
  j, z, w = get("HansenJResult"), get("LincomResult"), get("TestResult")
  table, = [v["data"] for v in out if v["result_type"] == "EstimateTableResult"]
  assert [m["name"] for m in table["models"]] == ["base", "stacked"]
  saved = table["models"][i]
  assert saved["covariance"] == "fixed_weight_sandwich_cr0"
  assert saved["sample"] == model["sample"]
  assert saved["covariance_matrix"] == model["fixed_weight_sandwich_covariance"]
  assert saved["linear_specification"]["hansen_j"] == j
  assert saved["linear_specification"]["instruments"] == model["instruments"]
  for copy, original in zip(saved["coefficients"], model["coefficients"], strict=True):
    assert copy == {k: original[k] for k in ("name","value","standard_error","statistic","p_value")}
  ref, = read(f"gmm-inference/{key}-tests.csv")
  assert j["cluster_count"] == 532 and j["degrees_of_freedom"] == q
  assert j["statistic"] == model["fixed_weight_j"] != model["author_updated_j"]
  near("J", j["statistic"], ref["J"])
  near("p", j["p_value"], ref["p"])
  assert w["df"] == 2 and w["is_chi2"] and z["df_residual"] is None
  near("wald", w["statistic"], ref["wald"])
  near("p_wald", w["p_value"], ref["p_wald"])
  for field in ("estimate", "standard_error", "statistic", "p_value", "ci_lower", "ci_upper"):
    near(field, z[field], ref[field])
  rows = read(f"gmm-inference/{key}.csv")
  assert len(rows) == 4256 and model["sample"]["retained_indices"] == list(range(4256))
  for row, saved, group in zip(rows, read(f"{key}_profiles.csv"), model["sample"]["cluster_groups"], strict=True):
    assert float(row["id"]) == float(saved["id"]) == float(group)
    assert float(row["year"]) == float(saved["year"])
    for field in ("fit", "se", "fit_lower", "fit_upper"):
      near(field, saved[field], row[field])
  print(f"{key} compared={len(errors)} max scaled={max(errors):.3g}")


if __name__ == "__main__":
  if not __debug__:
    raise RuntimeError("Run with Python assertions enabled")
  check(0, "panel", 4)
  check(1, "stacked", 67)
