"""Compare correction.td with the independent Xoshiro and R calculation."""

import csv
import gzip
import json
import math
from pathlib import Path
import re
import sys
import xml.etree.ElementTree as ET


def records(path):
  with path.open(encoding="utf-8", newline="") as stream:
    return list(csv.DictReader(stream))


def check_plot(plot, rows, check):
  root = ET.parse(plot).getroot()
  meta = root.attrib
  dx = float(meta["data-x-max"]) - float(meta["data-x-min"])
  dy = float(meta["data-y-max"]) - float(meta["data-y-min"])
  order = sorted(range(len(rows)), key=lambda i: float(rows[i]["w1"]))
  seen = []
  for path in root.iter():
    if path.get("class") != "line-series":
      continue
    key = path.get("data-variable")
    seen.append(key)
    assert list(map(int, path.get("data-row-indices").split(","))) == order
    points = re.findall(r"[ML]([^ ]+) ([^ML]+)", path.get("d"))
    for i, (px, py) in zip(order, points, strict=True):
      x = float(rows[i]["w1"])
      y = float(rows[i][key])
      expected_x = float(meta["data-plot-left"]) + (x-float(meta["data-x-min"]))*float(meta["data-plot-width"])/dx
      expected_y = float(meta["data-plot-top"]) + (float(meta["data-y-max"])-y)*float(meta["data-plot-height"])/dy
      check("pixels", px, expected_x, 2e-6)
      check("pixels", py, expected_y, 2e-6)
  assert seen == ["naive_pr", "w1_pr", "w1_pr_lower", "w1_pr_upper"]


def fields(f):
  values = dict(n=f["observation_count"], events=f["event_count"],
                ll=f["log_likelihood"], ll0=f["null_log_likelihood"], brier=f["brier_score"])
  for j, c in enumerate(f["coefficients"]):
    values["ab"[j]] = c["value"]
    for short, long in [("se", "standard_error"), ("z", "statistic"), ("p", "p_value"),
                        ("lo", "confidence_lower"), ("hi", "confidence_upper")]:
      values[short+str(j)] = c[long]
    for k, entry in enumerate(f["covariance"][j]):
      values[f"v{j}{k}"] = entry
  return values


def main(root, ref, stream):
  counts, maxima = {}, {}

  def check(label, actual, expected, tol):
    delta = abs(float(actual)-float(expected))
    if not math.isfinite(delta) or delta > tol:
      raise ValueError((label, actual, expected, delta, tol))
    maxima[label] = max(maxima.get(label, 0), delta)
    counts[label] = counts.get(label, 0) + 1

  by_kind = {"BinaryLogitResult": [], "EivLogitResult": []}
  for line in (root / "events").read_text(encoding="utf-8").splitlines():
    item = json.loads(line)
    if item["result_type"] in by_kind:
      by_kind[item["result_type"]].append(item["data"])
  ordinary = records(ref / "ordinary.csv")
  for native, baseline in zip(by_kind["BinaryLogitResult"], ordinary, strict=True):
    check("ordinary", native["log_likelihood"], baseline["ll"], 2e-8)
    for j, key in enumerate(["intercept", "slope"]):
      check("ordinary", native["coefficients"][j]["value"], baseline[key], 2e-8)

  rows = records(root / "correction.csv")
  target = records(ref / "rows.csv")
  assert len(target) == len(rows) == 1000
  with gzip.open(stream, "rt", encoding="utf-8") as f:
    uniforms = list(csv.DictReader(f))
  for row, expected, uniform in zip(rows, target, uniforms, strict=True):
    assert float(row["w0"]) == float(uniform["latent"])
    assert int(row["id"]) == int(uniform["row"])
    for key, value in expected.items():
      if key == "naive_pr":
        check("ordinary_pr", row[key], value, 2e-8)
      else:
        check("inputs", row[key], value, 0 if key in {"id","event"} else (3e-16 if key == "w0" else 1e-11))
  keys = ["w0","w004","w025","w1","w4","w9","robust"]
  for i, (native, key) in enumerate(zip(by_kind["EivLogitResult"], keys, strict=True)):
    baseline = ordinary[3 if key == "robust" else i]
    assert native["ratio"] == float(baseline["ratio"])
    assert native["proxy"] == ("w1" if key == "robust" else key)
    assert native["robust"] == (key == "robust")
    assert native["event_count"] == 889 and native["observation_count"] == 1000
    assert native["max_mean_score"] <= 1e-11
    if i == 0:
      assert native["threshold_log_likelihood"] is None
    else:
      check("limit", native["threshold_log_likelihood"], baseline["limit"], 2e-8)
    actual = fields(native)
    for entry in records(ref / f"{key}.csv"):
      check("fit", actual.pop(entry["key"]), entry["value"], 1e-8)
    assert not actual
    reference = records(ref / f"{key}_pred.csv")
    for row, wanted, pred in zip(rows, target, reference, strict=True):
      for suffix, col in [("pr", "pr"), ("se", "se"), ("pr_lower", "lo"), ("pr_upper", "hi")]:
        name = f"{key}_{suffix}"
        check("prediction", row[name], pred[col], 2e-9)
        wanted[name] = pred[col]
  check_plot(root / "probabilities.svg", target, check)
  assert counts == dict(ordinary=18, inputs=8000, ordinary_pr=1000, limit=6, fit=147,
                        prediction=28000, pixels=8000)
  for key, count in counts.items():
    print(f"{key:12} {count:6}   max absolute error {maxima[key]:.5g}")


if __name__ == "__main__":
  main(*map(Path, sys.argv[1:]))
