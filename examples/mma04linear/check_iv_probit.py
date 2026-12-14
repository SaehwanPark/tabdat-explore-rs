"""Cross-check both kinds of IV-probit probability against direct Gaussian ML."""

import csv
import json
import math
import re
import xml.etree.ElementTree as ET
from collections import Counter

count = Counter()
maximum = Counter()


def check(key, a, b, tol=1e-10):
  a, b = float(a), float(b)
  error = abs(a - b)
  assert math.isfinite(a) and math.isfinite(b) and error <= tol * (1 + abs(b)), (key, a, b)
  count[key] += 1
  maximum[key] = max(maximum[key], error)


def read(path, n):
  with open(path, encoding="utf-8", newline="") as stream:
    rows = list(csv.DictReader(stream))
  assert len(rows) == n
  return rows


def compare_inference(coefficients, reference):
  for actual, target in zip(coefficients, reference, strict=True):
    assert set(actual) == {"name", *target}
    for key in target:
      if key == "p_value" and 0 < float(target[key]) < 1e-5:
        check("log_tail", math.log(float(actual[key])), math.log(float(target[key])))
      else:
        check("inference", actual[key], target[key])


def compare_covariance(matrix, reference, names):
  for actual, target in zip(matrix, reference, strict=True):
    assert list(target) == names
    for v, ref in zip(actual, target.values(), strict=True):
      check("covariance", v, ref, 2e-12)


with open("iv_probit.jsonl", encoding="utf-8") as stream:
  events = [json.loads(row) for row in stream]
assert len(events) == 41 and all("error" not in r for r in events)
assert events[5]["result_type"] == "BinaryProbitResult"
ordinary = events[5]["data"]
for coef, target in zip(ordinary["coefficients"], read("reference_naive.csv", 2), strict=True):
  check("naive", coef["value"], target["value"], 1e-10)
pred = read("iv_probit_predictions.csv", 10000)
for row, source in zip(pred, read("reference_inputs.csv", 10000), strict=True):
  for name in ("id", "x", "z", "y", "event"):
    check("inputs", row[name], source[name], 0)
  check("naive", row["naive"], source["naive"], 1e-10)

for mode, index in (("observed", 7), ("robust", 16)):
  assert events[index]["result_type"] == "IvProbitResult"
  fit = events[index]["data"]
  prefix = f"reference_{mode}_"
  assert fit["observation_count"] == 10000 and fit["event_count"] == 7437
  assert fit["sample"] == {"total_observations": 10000, "dropped_observations": 0}
  assert fit["exogenous"] == [] and fit["endogenous"] == "x" and fit["instrument"] == "z"
  assert fit["estimator"] == "ivprobit" and fit["method"] == "exactly_identified_joint_gaussian_ml"
  assert fit["include_intercept"] and fit["cluster"] is None
  assert fit["robust"] == (mode == "robust")
  assert fit["reference_distribution"] == "asymptotic_standard_normal"
  assert fit["test_distribution"] == "asymptotic_chi_square"
  assert fit["confidence_level"] == 95 and not fit["weak_instrument_robust"]
  assert fit["converged"] and max(fit["max_abs_scaled_score"],
                                  fit["max_abs_scaled_newton_step"]) <= 1e-10
  check("multiplier", fit["covariance_multiplier"], 10000/9999 if mode == "robust" else 1, 1e-15)
  names = ["intercept", "x", "first:intercept", "first:z", "lnsigma", "athrho"]
  joint = fit["coefficients"] + fit["first_stage_coefficients"] + [fit["log_sigma"], fit["atanh_rho"]]
  assert fit["covariance_parameter_names"] == [b["name"] for b in joint] == names
  compare_inference(joint, read(prefix + "estimates.csv", 6))
  compare_covariance(fit["covariance_matrix"], read(prefix + "covariance.csv", 6), names)
  names = ["intercept", "x", "z"]
  assert [b["name"] for b in fit["conditional_coefficients"]] == names
  compare_inference(fit["conditional_coefficients"], read(prefix + "conditional_estimates.csv", 3))
  compare_covariance(fit["conditional_covariance"], read(prefix + "conditional_covariance.csv", 3), names)
  tests = [fit["excluded_instrument_test"], fit["exogeneity_test"]]
  metrics = [fit["log_likelihood"], fit["conditional_log_likelihood"],
             fit["first_stage_log_likelihood"], fit["sigma"], fit["rho"],
             tests[0]["statistic"], tests[1]["statistic"], fit["brier_score"],
             fit["first_stage_r_squared"]]
  for value, ref in zip(metrics, read(prefix + "metrics.csv", 9), strict=True):
    check("metrics", value, ref["x"])
  for pos, test in enumerate(tests, 1):
    table = events[index + pos]["data"]
    assert table["headers"] == ["Test", "Metric", "Value"]
    report = {r[1]: r[2] for r in table["rows"]}
    assert report["parameter"] == test["parameter"]
    assert report["df"] == test["degrees_of_freedom"] == 1
    assert report["chi2"] == test["statistic"]
    assert report["p_value"] == test["p_value"]
    assert report["observation_count"] == 10000
  for row, target in zip(pred, read(prefix + "predictions.csv", 10000), strict=True):
    for key, value in target.items():
      col = key.replace("lo", "pr_lower").replace("hi", "pr_upper")
      check("predictions", row[f"{mode}_{col}"], value, 2e-11)
    for column in ("pr", "conditional_pr"):
      base = f"{mode}_{column}"
      assert 0 <= float(row[base+"_lower"]) <= float(row[base]) <= float(row[base+"_upper"]) <= 1

grid = read("reference_grid.csv", 181)
for row, ref in zip(read("iv_probit_grid.csv", 181), grid, strict=True):
  assert list(row) == list(ref)
  for key in ref:
    check("grid", row[key], ref[key], 2e-11)
svg = ET.parse("iv_probit.svg").getroot()
meta = svg.attrib
x0, x1, y0, y1 = [float(meta[f"data-{k}"]) for k in ("x-min", "x-max", "y-min", "y-max")]
width, height, left, top = [float(meta[f"data-plot-{k}"]) for k in ("width", "height", "left", "top")]
keys = []
for path in svg.iter():
  if path.get("class") != "line-series":
    continue
  key = path.get("data-variable")
  keys.append(key)
  assert list(map(int, path.get("data-row-indices").split(","))) == list(range(181))
  points = re.findall(r"[ML]([^ ]+) ([^ML]+)", path.get("d"))
  for row, (px, py) in zip(grid, points, strict=True):
    check("pixels", px, left + width * (float(row["x"])-x0)/(x1-x0), 2e-10)
    check("pixels", py, top + height * (y1-float(row[key]))/(y1-y0), 2e-10)
assert keys == ["fixed", "given_one", "given_two", "given_three"]
assert count["inference"] + count["log_tail"] == 108
assert count["predictions"] == 200000 and count["pixels"] == 1448
for key in count:
  print(f"{key}: {count[key]}, max abs error {maximum[key]:.4g}")
