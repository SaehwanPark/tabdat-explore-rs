#!/usr/bin/env python3
"""Check ordered inputs, conditional posterior and current projections on RAND."""
import csv
import hashlib
import json
import math
from pathlib import Path
import sys

PIN = "8364cf9e53e32c794bcf0313a1590adcedf4e0526ba792884c7978cde169a628"
NAMES = "logc idp lpi fmde physlm disea hlthg hlthf hlthp linc lfam educdec xage female child fchild black".split()
TAGS = ["default", "strict", "decades"]


def records(path):
  with path.open(newline="") as stream:
    yield from csv.DictReader(stream)


def near(x, ref, label):
  assert math.isfinite(x) and math.isfinite(ref)
  err = abs(x-ref)
  assert err <= 1e-10 + 1e-11*abs(ref), (label, x, ref)
  return err


def check_fit(d, tag, ref):
  names = ["decades" if name == "xage" and tag == "decades" else name for name in NAMES]
  assert d["estimator"] == "bayesian_ridge" and d["outcome"] == "y"
  assert d["predictors"] == names == d["posterior_parameter_names"]
  assert d["sample"] == {"total_observations": 5574, "dropped_observations": 1293}
  assert d["observation_count"] == 4281
  assert d["include_intercept"] and d["intercept_treatment"] == "unpenalized_plugin"
  assert d["precision_update"] == "mackay" and d["prior_shape_rate"] == 1e-6
  assert d["tolerance"] == (.001 if tag == "default" else 1e-10)
  assert d["max_iterations"] == 300 and d["last_slope_change"] < d["tolerance"]
  assert d["converged"] and d["n_iter"] == (8 if tag == "default" else 22)
  assert d["credible_level"] == 95 and d["posterior_method"] == "conditional_gaussian_slopes"
  coef = d["coefficients"]
  assert [r["name"] for r in coef] == ["intercept"] + names
  assert all(c[k] is None for c in coef for k in ("standard_error", "statistic", "p_value"))
  assert [r["name"] for r in d["posterior"]] == names
  native = dict(n=d["observation_count"], iterations=d["n_iter"], converged=int(d["converged"]),
                alpha=d["alpha"], lambda_=d["lambda_"], effective_parameters=d["effective_slope_parameters"],
                rss=d["residual_sum_of_squares"], r_squared=d["r_squared"], intercept=coef[0]["value"])
  native["lambda"] = native.pop("lambda_")
  for i, v in enumerate(d["posterior"], 1):
    assert coef[i]["value"] == v["mean"]
    native[f"slope/{i}"] = v["mean"]
    for k in ["sd", "lower", "upper"]:
      native[f"{k}/{i}"] = v[k]
    for j, value in enumerate(d["posterior_covariance"][i-1], 1):
      native[f"cov/{i}/{j}"] = value
  expect = {r["field"]: float(r["value"]) for r in records(ref/(tag+"_ref.csv"))}
  assert native.keys() == expect.keys() and len(native) == 366
  errors = {key: near(x, expect[key], key) for key, x in native.items()}
  print(tag, len(native), "fields, max error", max(errors.values()),
        "max covariance error", max(v for k, v in errors.items() if k.startswith("cov/")))


def verify(run, ref):
  assert hashlib.sha256((run/"randdata.dta").read_bytes()).hexdigest() == PIN
  events = [json.loads(line) for line in (run/"events").read_text().splitlines()]
  assert len(events) == 15 and all("error" not in e for e in events)
  models = [e["data"] for e in events if e["result_type"] == "BayesRegressionResult"]
  for model, tag in zip(models, TAGS, strict=True):
    check_fit(model, tag, ref)
  source = ["source_position", "y"] + NAMES
  predictions = [tag + suffix for tag in TAGS for suffix in ("_xb", "_resid")]
  count = 0
  largest = 0.
  unit_change = 0.
  previous = 0
  for i, (a, b) in enumerate(zip(records(run/"bayes_predictions.csv"), records(ref/"rows.csv"), strict=True), 1):
    assert list(b) == source + predictions and list(a) == source + predictions[:4] + ["decades"] + predictions[4:]
    assert int(a["source_position"]) > previous
    previous = int(a["source_position"])
    for name in source:
      assert (a[name] == "") == (b[name] == "")
      if a[name]:
        assert float(a[name]) == float(b[name]), (i, name)
    assert float(a["decades"]) == float(a["xage"])/10
    for name in predictions:
      assert (a[name] == "") == (b[name] == "") == (name.endswith("_resid") and not b["y"])
      if a[name]:
        count += 1
        largest = max(largest, near(float(a[name]), float(b[name]), (i, name)))
    unit_change = max(unit_change, abs(float(a["strict_xb"])-float(a["decades_xb"])))
  assert i == 5574 and count == 29565 and unit_change > 0
  print(i * len(source), "source fields,", count, "predictions, max error", largest)
  print("Largest absolute change in log prediction, years to decades", unit_change)


if __name__ == "__main__":
  if len(sys.argv) != 3:
    raise SystemExit("usage: check_bayes.py JSON_RUN_DIRECTORY R_REFERENCE_DIRECTORY")
  verify(*map(Path, sys.argv[1:]))
