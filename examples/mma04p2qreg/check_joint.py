"""Compare the full sqreg joint fit, tests, affine forms and current rows with R."""
import json
import math
from pathlib import Path
import sys

from check_sandwich import read


def compare(events, profiles, ref):
  table = read(ref / "profiles.csv")
  n = len(table)
  assert n in (5999, 103)
  iid = n == 5999
  if iid:
    used, df, reps, seed = 5006, 5004, 200, "10101"
    names, grid = ["lntotal"], list(range(5, 100, 5))
    source = ["source_row", "lntotal", "lnmed"]
  else:
    used, df, reps, seed = 100, 19, 80, "918273"
    names, grid = ["x", "z"], [25, 50, 75]
    source = ["row", "y", "x", "z", "group"]
  assert sum(all(r[k] for k in source) for r in table) == used
  stream = [json.loads(line) for line in events.read_text().splitlines()]
  expected = ["LoadResult"] + ["SqlCreateResult"] * iid + [
    "IsidResult", "JointQuantileResult", "TestResult", "LincomResult", "TestResult",
    "LincomResult"
  ] + ["PredictionResult"] * 5 + ["GenerateResult", "ExportResult"]
  assert [x["result_type"] for x in stream] == expected
  assert all(x["schema_version"] == 1 for x in stream)
  fit, pair, difference, joint, spread = (x["data"] for x in stream[-12:-7])
  tag = "iid" if iid else "whole_cluster"
  assert fit["estimator"] == f"{tag}_pairs_bootstrap_joint_quantiles"
  assert fit["covariance_convention"] == f"common_{tag}_pairs_b_minus_1"
  assert fit["seed"] == seed and fit["replications"] == reps
  assert fit["rng"] == "xoshiro256++/splitmix64/u64-rejection-v1"
  assert fit["confidence_level"] == 95 and fit["interval_method"] == "percentile_r_type7"
  assert not fit["simultaneous_coverage"] and fit["include_intercept"]
  assert fit["outcome"] == ("lnmed" if iid else "y") and fit["predictors"] == names
  assert fit["sample"] == {"total_observations": n, "dropped_observations": n - used}
  assert fit["observation_count"] == used
  assert fit["restriction_reference"] == "student_t_and_wald_f" and fit["inference_df"] == df
  assert fit["approximate_inference"] is True
  rule = "observations_minus_parameters_per_equation" if iid else "clusters_minus_one"
  assert fit["inference_df_rule"] == rule
  assert "draws" not in fit
  if iid:
    assert "cluster_count" not in fit and "replicate_observation_counts" not in fit
  else:
    assert fit["cluster_variable"] == "group" and fit["cluster_count"] == 20
    assert fit["cluster_sizes"] == [4, 5, 6, 5] * 5
    assert len(fit["replicate_observation_counts"]) == reps

  equations = [f"q{q:02d}" for q in grid]
  labels = [f"{eq}__{k}" for eq in equations for k in ["intercept"] + names]
  p = len(labels)
  assert fit["quantiles"] == [q / 100 for q in grid] and fit["equations"] == equations
  assert fit["covariance_parameter_names"] == [b["name"] for b in fit["coefficients"]] == labels
  assert len(fit["covariance_matrix"]) == p and all(len(r) == p for r in fit["covariance_matrix"])
  for q, t in enumerate([pair, joint], 1):
    assert t["df"] == len(t["constraints"]) == q and t["df_residual"] == df
    assert not t["is_chi2"]
  for stat in difference, spread:
    assert stat["df_residual"] == df and stat["ci_level"] == 95
  results = dict(fit=fit, pair=pair, difference=difference, joint=joint, spread=spread)

  checks = 0
  maximum = tail = 0.0

  def compare_value(key, x, y):
    nonlocal checks, maximum, tail
    checks += 1
    if y == "":
      assert x == "", (key, x, y)
      return
    x, y = float(x), float(y)
    assert math.isfinite(x) and math.isfinite(y), (key, x, y)
    if key.endswith("p_value"):
      error = abs(x - y) / max(1e-300, abs(y))
      assert error < 1e-8, (key, x, y, error)
      tail = max(tail, error)
    else:
      error = abs(x - y) / max(1, abs(y))
      assert error < 1e-10, (key, x, y, error)
      maximum = max(maximum, error)

  refs = read(ref / "reference.csv")
  size = p * (6 + p) + 16 + (0 if iid else reps)
  assert len(refs) == len({r["path"] for r in refs}) == size
  for r in refs:
    value = results
    for k in r["path"].split("/"):
      value = value[int(k)] if k.isdigit() else value[k]
    compare_value(r["path"], value, r["expected"])
  for i, (row, truth) in enumerate(zip(read(profiles), table, strict=True), 1):
    assert list(row) == list(truth) and len(row) == len(source) + 10
    assert list(row)[:len(source)] == source and int(row[source[0]]) == i
    for k in source:
      if truth[k]:
        assert float(row[k]) == float(truth[k]), (i, k, row[k], truth[k])
      else:
        assert row[k] == ""
    for k in list(row)[len(source):]:
      compare_value(f"{k}[{i}]", row[k], truth[k])
  assert checks == size + n * 10
  print(f"{checks} R checks on {n} rows, max scaled error {maximum:.3g}, "
        f"max relative p error {tail:.3g}")


if __name__ == "__main__":
  compare(*map(Path, sys.argv[1:]))
