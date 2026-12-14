#!/usr/bin/env python3
"""Developer check for the original-data quantile covariance comparison."""
import csv
import hashlib
import json
import math
from pathlib import Path
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
GRID = [5, 10, 25, 50, 75, 90, 95]
TAGS = {
  "iid": "iid_location_hall_sheather_residual_spacing",
  "robust": "robust_hc0_hall_sheather_uniform_kernel",
  "cluster": "cluster_cr0_hall_sheather_uniform_kernel",
}


def read(path):
  with path.open(newline="") as stream:
    return list(csv.DictReader(stream))


def fits(path):
  events = [json.loads(line) for line in path.read_text().splitlines()]
  assert len(events) == 33 and all("error" not in e for e in events)
  rows = [e["data"] for e in events if e["result_type"] == "QuantileRegressionResult"]
  assert len(rows) == 21
  cases = {}
  for i, fit in enumerate(rows):
    mode = list(TAGS)[i % 3]
    percent = GRID[i // 3]
    assert fit["covariance"] == TAGS[mode] and fit["quantile"] == percent / 100
    assert fit["outcome"] == "lnmed" and fit["predictors"] == ["lntotal"]
    assert fit["include_intercept"] and fit["observation_count"] == 5006
    assert fit["sample"] == {"total_observations": 5999, "dropped_observations": 993}
    assert fit["covariance_parameter_names"] == ["intercept", "lntotal"]
    assert fit["reference_distribution"] == "asymptotic_standard_normal"
    assert fit["confidence_level"] == 95
    assert fit["relative_duality_gap"] <= 1e-8 and fit["max_score_violation"] <= 1e-7
    if mode == "iid":
      assert "sandwich" not in fit
    else:
      s = fit["sandwich"]
      assert s["cluster_variable"] == ("commune" if mode == "cluster" else None)
      assert s["cluster_count"] == (194 if mode == "cluster" else None)
      assert s["zero_residual_count"] == 2
      base = rows[i - i % 3]
      for b, a in zip(fit["coefficients"], base["coefficients"], strict=True):
        assert (b["name"], b["value"]) == (a["name"], a["value"])
      assert fit["check_loss"] == base["check_loss"]
    cases[f"q{percent}_{mode}"] = fit
  return cases


def inference(cases, ref):
  checks = read(ref / "reference.csv")
  assert len(checks) == len({(r["case"], r["path"]) for r in checks}) == 560
  differences = []
  for row in checks:
    path = row["path"]
    value = cases[row["case"]]
    for key in path.strip("/").split("/"):
      value = value[int(key)] if isinstance(value, list) else value[key]
    target = float(row["expected"])
    assert math.isfinite(value) and math.isfinite(target)
    if path.endswith(("p_value", "tolerance")):
      tolerance = 1e-8 * abs(target) + 1e-300
    elif isinstance(value, int):
      tolerance = 0
    else:
      tolerance = 1e-10 + 1e-12 * abs(target)
    assert abs(value - target) <= tolerance, (row, value)
    differences.append(abs(value - target))
  print("21 fits, 560 independent checks, maximum absolute difference", max(differences))


def predictions(native, ref):
  out = read(native / "commune_predictions.csv")
  expected = read(ref / "predictions.csv")
  columns = ["source_row", "commune", "lntotal", "lnmed"]
  predicted = [f"q{i}" for i in GRID] + ["residual95"]
  assert list(out[0]) == list(expected[0]) == columns + predicted
  assert len(out) == len(expected) == 5999
  assert sum(r["lnmed"] == "" for r in out) == 993
  assert sum(float(r["lnmed"]) == 0 for r in out if r["lnmed"]) == 2
  differences = []
  for i, (a, b) in enumerate(zip(out, expected, strict=True), 1):
    assert a["source_row"] == str(i)
    for k in columns + predicted:
      assert (a[k] == "") == (b[k] == ""), (i, k)
      if not a[k]:
        continue
      if k in columns:
        assert float(a[k]) == float(b[k]), (i, k)
      else:
        diff = abs(float(a[k]) - float(b[k]))
        assert diff < 1e-10, (i, k, diff)
        differences.append(diff)
  assert len(differences) == 5999 * 7 + 5006
  print("5,999 ordered source rows, 41,993 predictions, 5,006 residuals, maximum absolute difference",
        max(differences))


if __name__ == "__main__":
  if len(sys.argv) != 4:
    raise SystemExit("usage: check_sandwich.py vietnam_ex1.dta qreg0902.dta JSON_RUN_DIRECTORY")
  vietnam, qreg, native = map(Path, sys.argv[1:])
  for path, digest in [
    (vietnam, "0ea6639f93a5bc3f53bcbd26b6865ad6908a04f41ab04d90e7c9aa4b7e9787bf"),
    (qreg, "dde11a4259bca28c44a3d193b36672a256c169ccb1a387ff80f58bb151a8415a")
  ]:
    assert hashlib.sha256(path.read_bytes()).hexdigest() == digest, path
  with tempfile.TemporaryDirectory() as work:
    subprocess.run(["Rscript", HERE / "sandwich_reference.R", vietnam, qreg, work], check=True)
    inference(fits(native / "events"), Path(work))
    predictions(native, Path(work))
