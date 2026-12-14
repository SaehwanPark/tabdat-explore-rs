"""Check the JSON replay and exports against independent R output in this folder."""
import csv
import json
import math
from pathlib import Path


def read_csv(name):
  with Path(name).open(newline="") as source:
    return list(csv.DictReader(source))


def match(actual, expected, *, probability=False):
  assert math.isfinite(actual) and math.isfinite(expected)
  error = abs(actual-expected)
  if probability:
    # Preserve underflow and relative accuracy in small tails.
    assert error <= 1e-8*abs(expected), (actual, expected)
  else:
    # QR versus numerical differentiation and independent moment accumulation.
    assert error <= 1e-10, (actual, expected)
  return error


def check():
  events = list(map(json.loads, Path("cf.out").read_text().splitlines()))
  assert len(events) == 29 and all("error" not in item for item in events)
  reports = [item["data"] for item in events]
  source, exported = read_csv("iv.csv"), read_csv("cf_predictions.csv")
  assert len(exported) == len(source) == 10000
  for i, (raw, row) in enumerate(zip(source, exported, strict=True), 1):
    assert int(row["id"]) == i
    assert all(float(row[k]) == float(raw[k]) for k in ("id", "x", "y", "z", "u", "v"))
    z = float(raw["z"])
    assert float(row["zcube"]) == z*z*z
  stats, predictions = [], []
  fields = ("value", "standard_error", "statistic", "p_value", "confidence_lower", "confidence_upper")
  for start, key, instruments in [(4, "single", ["z"]), (12, "cubic", ["zcube"]),
                                   (20, "both", ["z", "zcube"])]:
    iv, diagnostic, default, robust, first, test = reports[start:start+6]
    assert diagnostic["excluded_instruments"] == instruments
    assert diagnostic["observation_count"] == len(source)
    reference = read_csv(key+"_ref.csv")
    for mode, report in [("homo", default), ("robust", robust)]:
      assert report["instruments"] == instruments and report["include_intercept"]
      assert report["observation_count"] == 10000 and report["sample"]["dropped_observations"] == 0
      assert report["cluster"] is None and report["robust"] == (mode == "robust")
      assert [c["name"] for c in report["coefficients"]] == ["intercept", "x", "cf_residual"]
      assert [c["name"] for c in report["first_stage_coefficients"]] == ["intercept", *instruments]
      for a, b in zip(iv["coefficients"], report["coefficients"][:2], strict=True):
        match(a["value"], b["value"])
      values = [report["first_stage_r_squared"], report["r_squared"]]
      probabilities = set()
      for coefficient in report["first_stage_coefficients"] + report["coefficients"]:
        probabilities.add(len(values)+3)
        values.extend(coefficient[field] for field in fields)
      for row in report["covariance_matrix"]:
        values.extend(row)
      for j, (actual, ref) in enumerate(zip(values, reference, strict=True)):
        stats.append(match(actual, float(ref[mode]), probability=j in probabilities))
    expected_first = [coef[k] for coef in robust["first_stage_coefficients"] for k in fields[:4]]
    assert [r[2] for r in first["rows"]] == [*expected_first, 10000, robust["first_stage_r_squared"]]
    control = robust["coefficients"][-1]
    assert [r[2] for r in test["rows"]] == [
      "cf_residual", *(control[k] for k in fields[:4]), 95,
      control["confidence_lower"], control["confidence_upper"], "normal", "not_available"
    ]
    for row, ref in zip(exported, read_csv(key+"_pred.csv"), strict=True):
      for target, name in [("xb", "xb"), ("e", "residuals")]:
        predictions.append(match(float(row[key+"_"+target]), float(ref[name])))
  assert len(stats) == 376 and len(predictions) == 60000
  print(f"{len(stats)} statistics, max error {max(stats):.4g}")
  print(f"{len(predictions)} predictions, max error {max(predictions):.4g}")


if __name__ == "__main__":
  check()
