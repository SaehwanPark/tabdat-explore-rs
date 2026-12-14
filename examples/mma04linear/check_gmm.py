"""Compare both GMM scripts in this directory with gmm_reference.R (base R)."""
import csv
import json
import math
from pathlib import Path


def read(file):
  with open(file, newline="", encoding="utf-8") as src:
    return list(csv.DictReader(src))


def check(key, n, jsonl, index):
  out = [json.loads(line) for line in Path(jsonl).read_text().splitlines()]

  def get(typ):
    return [x["data"] for x in out if x["result_type"] == typ][index]

  def ref(name):
    return read(f"gmm-reference/{key}-{name}.csv")

  errors = []
  tails = []

  def near(field, actual, expected):
    x, y = float(actual), float(expected)
    if not (math.isfinite(x) and math.isfinite(y)):
      raise ValueError((key, field, x, y))
    if field in ("p", "p_value", "p_wald"):
      err = abs(x-y)/max(abs(y), 1e-300)
      tails.append(err)
      tol = 1e-7
    else:
      err = abs(x-y)/(1+abs(y))
      errors.append(err)
      tol = 1e-9
    if err > tol:
      raise ValueError((key, field, x, y, err))

  fit = get("LinearGmmResult")
  sample = fit["sample"]
  first, second = get("EstimateTableResult")["models"]
  source = get("RegressionResult")
  assert first["estimator"] == "2sls" and first["reference_distribution"] == "student_t"
  for field in ("coefficients", "covariance_matrix", "covariance_parameter_names", "observation_count"):
    assert first[field] == source[field]
  # RegressionResult includes the counts. Stored reports include row membership as well.
  for field in ("total_observations", "dropped_observations"):
    assert first["sample"][field] == source["sample"][field]
  assert second["estimator"] == "two_step_linear_gmm"
  assert second["reference_distribution"] == "asymptotic_standard_normal"
  assert second["inference_degrees_of_freedom"] is None
  for field in ("sample", "include_intercept", "covariance_parameter_names",
                "observation_count", "cluster_variable", "cluster_count", "outcome", "predictors"):
    assert second[field] == fit[field]
  spec = second["linear_specification"]
  assert spec["kind"] == "two_step_gmm"
  assert spec["hansen_j"] == get("HansenJResult")
  for field in ("exogenous", "endogenous", "instruments"):
    assert spec[field] == first["linear_specification"][field]
  assert second["covariance_matrix"] == fit["fixed_weight_sandwich_covariance"]
  for copy, original in zip(second["coefficients"], fit["coefficients"], strict=True):
    assert copy == {k: original[k] for k in ("name","value","standard_error","statistic","p_value")}
  assert first["sample"] == second["sample"]
  assert sample["total_observations"] == fit["observation_count"] == n
  assert sample["retained_indices"] == list(range(n))
  assert sample["dropped_observations"] == 0 and sample["weights"] is None
  panel = key == "demand_cluster"
  assert fit["moment_covariance"] == ("uncentered_cluster_cr0" if panel else "uncentered_row_hc0")
  assert fit["cluster_count"] == (48 if panel else None)
  assert fit["include_intercept"] and fit["covariance_correction"] == 1.
  rows = ref("data")
  assert len(rows) == n
  assert sample["cluster_groups"] == ([r["state"] for r in rows] if panel else None)
  exported = read(f"{key}_gmm.csv")
  for actual, row in zip(exported, rows, strict=True):
    assert actual.keys() == row.keys()
    for col, value in row.items():
      if col == "state":
        assert actual[col] == value
      else:
        near(col, actual[col], value)

  expected = ref("fit")
  names = [r["name"] for r in expected]
  assert fit["covariance_parameter_names"] == names
  assert fit["predictors"] == names[1:]
  assert fit["instrument_names"] == names[:-1]+(["z", "zcube"] if key == "iv" else ["tdiff", "rtax"])
  pilot = get("RegressionResult")["coefficients"]
  for coef, orig, row in zip(fit["coefficients"], pilot, expected, strict=True):
    assert coef["name"] == orig["name"] == row["name"]
    near("pilot", orig["value"], row["pilot"])
    for field in ("value", "standard_error", "statistic", "p_value", "confidence_lower", "confidence_upper"):
      near(field, coef[field], row[field])
  for actual, row in zip(fit["fixed_weight_sandwich_covariance"], ref("vcov"), strict=True):
    for a, b in zip(actual, row.values(), strict=True):
      near("vcov", a, b)

  tests, = ref("tests")
  j = get("HansenJResult")
  assert j["degrees_of_freedom"] == fit["overidentification_df"] == 1
  assert j["statistic"] == fit["fixed_weight_j"] and j["p_value"] == fit["fixed_weight_j_p_value"]
  near("J", j["statistic"], tests["J"])
  near("p", j["p_value"], tests["p"])
  near("score", get("RobustOveridScoreResult")["statistic"], tests["score"])
  combo = get("LincomResult")
  assert combo["df_residual"] is None
  for field in ("estimate", "standard_error", "statistic", "p_value", "ci_lower", "ci_upper"):
    near(field, combo[field], tests[field])
  joint = get("TestResult")
  assert joint["is_chi2"] and joint["df"] == 2
  near("wald", joint["statistic"], tests["wald"])
  near("p_wald", joint["p_value"], tests["p_wald"])
  print(f"{key} N={n} compared={len(errors)+len(tails)} "
        f"max scaled={max(errors):.3g} max tail relative={max(tails):.3g}")


if __name__ == "__main__":
  if not __debug__:
    raise RuntimeError("Run with Python assertions enabled")
  check("iv", 10000, "iv.jsonl", 0)
  check("demand", 48, "demand.jsonl", 0)
  check("demand_cluster", 96, "demand.jsonl", 1)
