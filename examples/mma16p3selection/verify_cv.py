"""Compare the three JSON fits and both CSV exports with cv_reference.R."""

import csv
import json
import math
from pathlib import Path
import sys


def records(path):
  with path.open(encoding="utf-8", newline="") as stream:
    return list(csv.DictReader(stream))


def main(root, ref):
  maxima = {}
  counts = {}

  def check(label, observed, target, tolerance):
    delta = abs(float(observed) - float(target))
    if not math.isfinite(delta) or delta > tolerance:
      raise ValueError((label, observed, target, tolerance))
    maxima[label] = max(maxima.get(label, 0), delta)
    counts[label] = counts.get(label, 0) + 1

  rows = records(root / "cv_predictions.csv")
  reference = records(ref / "rows.csv")
  assert len(rows) == len(reference) == 5574
  for row, wanted in zip(rows, reference, strict=True):
    assert row.keys() == wanted.keys()
    for key, value in wanted.items():
      if not value:
        assert not row[key], (key, row[key])
      elif key.endswith(("_e", "_xb")):
        check("prediction", row[key], value, 2e-10)
      else:
        check("source", row[key], value, 0)

  seen = set()
  for line in (root / "events").read_text(encoding="utf-8").splitlines():
    event = json.loads(line)
    assert "error" not in event
    data = event["data"]
    if "grid" not in data:
      continue
    kind = data["estimator"].removeprefix("cv")
    assert kind not in seen
    seen.add(kind)
    assert data["fold_sizes"] == [718, 717, 717, 717, 717]
    assert data["sample"] == {"total_observations": 5574, "dropped_observations": 1988}
    grid = records(ref / f"{kind}_grid.csv")
    for i, (item, target) in enumerate(zip(data["grid"], grid, strict=True)):
      assert item["alpha"] == float(target["alpha"])
      ratio = None if target["ratio"] == "NA" else float(target["ratio"])
      assert item["l1_ratio"] == ratio
      assert (data["selected_index"] == i) == (target["chosen"] == "1")
      if target["chosen"] == "1":
        assert data["selected_alpha"] == item["alpha"]
        assert data["selected_l1_ratio"] == ratio
        assert data["mean_mse"] == item["mean_mse"]
      assert len(item["fold_mse"]) == 5
      for j, mse in enumerate(item["fold_mse"], 1):
        check("fold", mse, target[f"fold{j}"], 2e-10)
      check("mean", item["mean_mse"], target["mean"], 2e-10)
    fit = dict(n=data["observation_count"], alpha=data["alpha"],
               l1=data["l1_penalty"], l2=data["l2_penalty"],
               selected=len(data["selected_predictors"]), objective=data["penalized_objective"],
               rss=data["rss"], r_squared=data["r_squared"])
    assert [c["name"] for c in data["coefficients"]] == ["intercept", *data["predictors"]]
    for coefficient in data["coefficients"]:
      fit["screen_" + coefficient["name"]] = coefficient["value"]
    for entry in records(ref / f"{kind}_fit.csv"):
      key = entry["field"]
      check("rss" if key == "rss" else "refit", fit.pop(key), entry["value"],
            2e-9 if key == "rss" else 2e-10)
    assert not fit
  assert seen == {"lasso", "ridge", "elasticnet"}

  metrics = {r["model"]: r for r in records(ref / "evaluation.csv")}
  for row in records(root / "cv_evaluation.csv"):
    target = metrics.pop(row["model"])
    assert row["n_test"] == target["n_test"] == "695"
    for key in ["rmse", "mae"]:
      check("test", row[key], target[key], 2e-10)
  assert not metrics
  assert counts["fold"] == 360 and counts["mean"] == 72
  assert counts["prediction"] == 3 * (5574 + 3586) and counts["test"] == 8
  for key, count in counts.items():
    print(f"{key:12} {count:6}   max absolute error {maxima[key]:.4g}")


if __name__ == "__main__":
  main(*map(Path, sys.argv[1:]))
