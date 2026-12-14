#!/usr/bin/env python3
"""Check the native ZIP/ZINB2 or hurdle RAND run against a separate R likelihood and reader."""
import csv
import hashlib
import json
import math
from pathlib import Path
import sys

PIN = "8364cf9e53e32c794bcf0313a1590adcedf4e0526ba792884c7978cde169a628"
COUNT = "logc idp lpi fmde physlm disea hlthg hlthf hlthp linc lfam educdec xage female child fchild black".split()
GATE = "logc idp physlm female child".split()
PRED = "xb n pr pmf0 pmf2 cdf2 residuals pearson".split()
MISSING = {9746, 10153, 10400, 10859}


def rows(path):
  with path.open(newline="") as stream:
    yield from csv.DictReader(stream)


def get(obj, path):
  for name in path.split("/"):
    obj = obj[int(name)] if isinstance(obj, list) else obj[name]
  return obj


def near(actual, expected, key):
  assert math.isfinite(actual) and math.isfinite(expected), (key, actual, expected)
  if key.endswith("/p_value"):
    tolerance = 2e-6 * abs(expected) + 1e-300
  elif isinstance(actual, int):
    tolerance = 0
  else:
    tolerance = 1e-8 + 1e-11 * abs(expected)
  difference = abs(actual - expected)
  assert difference <= tolerance, (key, actual, expected, tolerance)
  return difference


def check_fit(events, model, ref):
  hurdle = model in ("poisson", "negbin")
  nb = model in ("zinb", "negbin")
  gate = "positive" if hurdle else "inflate"
  kind = "HurdleRegressionResult" if hurdle else ("ZinbRegressionResult" if nb else "ZipRegressionResult")
  estimator = ("hurdle_" if hurdle else "zero_inflated_") + ("nb2" if nb else "poisson")
  results = [e["data"] for e in events if e["result_type"] == kind and e["data"]["estimator"] == estimator]
  assert len(results) == 3
  names = [f"count:{n}" for n in ["intercept"] + COUNT]
  names.extend(f"{gate}:{n}" for n in ["intercept"] + GATE)
  if nb:
    names.append("lnalpha")
  modes = ["nonrobust", "robust", "cluster(person)"]
  methods = ["joint_observed_information", "joint_score_sandwich_n_over_n_minus_1",
             "joint_score_sandwich_g_over_g_minus_1"]
  for i, data in enumerate(results):
    assert data["observation_count"] == 20186 and data["observed_zeros"] == 6308
    assert data["sample"] == {"total_observations": 20190, "dropped_observations": 4}
    assert data["outcome"] == "y" and data["predictors"] == COUNT
    assert data[gate + "_predictors"] == GATE and data["include_intercept"]
    if hurdle:
      assert data["zero_truncated"] and data["positive_link"] == "logit"
      assert data["positive_observations"] == 13878
      assert "inflation_link" not in data and "inflate_predictors" not in data
      assert data["null_model"] == "count_and_positive_intercepts"
    else:
      assert data["inflation_link"] == "logit" and "positive_predictors" not in data
    assert data["covariance_parameter_names"] == names
    assert data["parameter_count"] == len(names)
    assert [c["name"] for c in data["coefficients"]] == names
    assert data["covariance"] == modes[i] and data["covariance_method"] == methods[i]
    assert data["covariance_multiplier"] == [1, 20186/20185, 5908/5907][i]
    assert data["confidence_level"] == 95
    assert data["reference_distribution"] == "asymptotic_standard_normal"
    assert data["converged_starts"] == 2 and data["max_abs_scaled_score"] <= 1e-10
    assert data["max_abs_scaled_newton_step"] <= 1e-9
    assert data["log_likelihood"] == results[0]["log_likelihood"]
    assert [c["value"] for c in data["coefficients"]] == [c["value"] for c in results[0]["coefficients"]]
    if model == "zinb":
      assert data["null_model"] == "unavailable_no_interior_null_fit"
      assert data["log_likelihood_null"] is None and data["pseudo_r_squared"] is None
  assert results[2]["cluster"] == {"variable": "person", "group_count": 5908}
  seen = set()
  cov = []
  for row in rows(ref / (model + "_ref.csv")):
    path = row["path"]
    assert path not in seen
    seen.add(path)
    mode, key = path.split("/", 1)
    fit = results[["nonrobust", "robust", "cluster"].index(mode)] if mode else results[0]
    err = near(get(fit, key), float(row["value"]), path)
    if key.startswith("covariance_matrix/"):
      cov.append(err)
  assert len(seen) == (2169 if not nb else (2335 if hurdle else 2333))
  assert len(cov) == 3 * len(names)**2
  gof = [e["data"] for e in events if e["result_type"] == "TableResult"]
  assert len(gof) == 2
  table = gof[int(nb)]
  assert table["headers"] == ["Metric", "Value"]
  reference = results[2]
  expected = ["log_likelihood", "log_likelihood_null", "pseudo_r_squared", "pearson_chi2", "aic", "bic"]
  expected += (["lnalpha"] if nb else []) + ["observation_count", "observed_zeros", "expected_zeros"]
  assert [k for k, _ in table["rows"]] == expected
  for name, value in table["rows"]:
    target = reference["coefficients"][-1]["value"] if name == "lnalpha" else reference[name]
    assert value == target, (name, value, target)
  print(model, len(seen), "reference fields,", len(cov), "covariance cells, maximum covariance error", max(cov))


def check_rows(native, ref, models, hurdle):
  inputs = ["source_row", "person", "study_year", "y"] + COUNT
  fields = PRED[:3] + ["positive"] + PRED[3:] if hurdle else PRED
  output = "hurdle_predictions.csv" if hurdle else "zero_inflated_predictions.csv"
  predictions = {m: rows(ref / (m + "_pred.csv")) for m in models}
  columns = [m + "_" + name for m in models for name in fields]
  ids = set()
  count = 0
  max_error = 0
  total = 0
  pairs = zip(rows(native / output), rows(ref / "source.csv"), strict=True)
  for i, (a, b) in enumerate(pairs, 1):
    assert list(a) == inputs + columns and list(b) == inputs
    assert a["source_row"] == str(i)
    for col in inputs:
      assert (a[col] == "") == (b[col] == ""), (i, col)
      if a[col]:
        assert float(a[col]) == float(b[col]), (i, col, a[col], b[col])
    if i in MISSING:
      assert not a["educdec"] and all(not a[name] for name in columns)
      continue
    ids.add((a["person"], a["study_year"]))
    total += int(float(a["y"]))
    for m in models:
      r = next(predictions[m])
      assert int(r["i"]) == count
      for name in fields:
        key = m + "_" + name
        diff = near(float(a[key]), float(r[name]), key)
        max_error = max(max_error, diff)
      pr = float(a[m + "_pr"])
      zero = float(a[m + "_pmf0"])
      assert 0 <= zero <= float(a[m + "_cdf2"]) <= 1
      if hurdle:
        assert 0 <= pr <= 1 and abs(pr + zero - 1) < 1e-14
        positive = float(a[m + "_positive"])
        assert positive >= 1 and abs(pr * positive - float(a[m + "_n"])) < 1e-12
      else:
        assert 0 <= pr <= zero
    count += 1
  assert i == 20190 and count == len(ids) == 20186 and total == 57746
  assert len({person for person, _ in ids}) == 5908
  assert all(next(stream, None) is None for stream in predictions.values())
  print(i * len(inputs), "source fields,", len(columns) * count, "predictions, maximum error", max_error)


if __name__ == "__main__":
  hurdle = sys.argv[1:2] == ["--hurdle"]
  args = sys.argv[2:] if hurdle else sys.argv[1:]
  if len(args) != 2:
    raise SystemExit("usage: check_zero_inflated.py [--hurdle] JSON_RUN_DIRECTORY R_REFERENCE_DIRECTORY")
  native, ref = map(Path, args)
  assert hashlib.sha256((native / "randdata.dta").read_bytes()).hexdigest() == PIN
  events = [json.loads(line) for line in (native / "events").read_text().splitlines()]
  assert len(events) == (31 if hurdle else 29) and all("error" not in e for e in events)
  models = ["poisson", "negbin"] if hurdle else ["zip", "zinb"]
  for model in models:
    check_fit(events, model, ref)
  check_rows(native, ref, models, hurdle)
