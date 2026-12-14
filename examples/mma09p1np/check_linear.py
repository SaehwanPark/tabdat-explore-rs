"""Check the PSID sample, linear inference and plotted confidence limits."""

import csv
import hashlib
from pathlib import Path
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


for name, digest in [
  ("psidf3050.dat", "2f24024edd599e74305924165e981790f96badb5f03048587a1b57cb74ce8346"),
  ("mma09p1np.do", "fdd77b2a381aa4f62c41ea570388764b4f20a54ce0c2fd91af8a83bd8d525ae4"),
  ("mma09p1np.txt", "7f126f34b82db86480c3fe47e86e241c74271b650bd7e708757785ef559c01f8"),
]:
  assert hashlib.sha256(Path(name).read_bytes()).hexdigest() == digest, name
events = [json.loads(line) for line in Path("native.jsonl").read_text().splitlines()]
assert len(events) == 38 and not any(e.get("error") for e in events)
fits = [e["data"] for e in events if e["result_type"] == "RegressionResult"]
grid = read("wages_schooling.csv", 14)
data = read("wages_linear.csv", 177)
rows = read("wage_ref.csv", 177)
for mode, fit, cov in zip(["classic", "robust", "cluster", "group"], fits,
    ["nonrobust", "robust", "cluster(intnum)", "robust"], strict=True):
  assert fit["observation_count"] == 177 and fit["covariance"] == cov
  names = ["intercept", "educatn"]
  if mode == "group":
    names = ["intercept", "partner_1", "educatn", "partner_1__interaction__educatn"]
  assert fit["covariance_parameter_names"] == names
  assert fit["df_residual"] == 177-len(names)
  reference = read(f"wage_{mode}_fit.csv", len(names))
  for actual, covariance, name, ref in zip(fit["coefficients"], fit["covariance_matrix"],
      names, reference, strict=True):
    assert actual["name"] == name
    assert int(ref["df"]) == (169 if mode == "cluster" else fit["df_residual"])
    for col, key in [("value", "beta"), ("standard_error", "se"), ("statistic", "stat"), ("p_value", "p")]:
      check("fit", actual[col], ref[key], 2e-11)
    for value, target in zip(covariance, list(ref.values())[5:], strict=True):
      check("covariance", value, target, 2e-11)
  if mode == "group":
    test = events[17]["data"]
    assert test["df"] == 1 and test["df_residual"] == 173 and not test["is_chi2"]
    check("interaction", test["statistic"], float(reference[-1]["stat"])**2, 2e-11)
    check("interaction", test["p_value"], reference[-1]["p"], 2e-11)
for actual, ref in zip(data, rows, strict=True):
  for i, (key, val) in enumerate(ref.items()):
    check("inputs" if i < 7 else "predictions", actual[key], val, 2e-11 if i >= 7 else 2e-15)
  for stem in ["classic", "robust", "cluster", "partner0", "partner1"]:
    assert float(actual[stem + "_lower"]) < float(actual[stem]) < float(actual[stem + "_upper"])
lookup = {int(r["educatn"]): r for r in rows}
for row, grade in zip(grid, sorted(lookup), strict=True):
  for key, val in row.items():
    check("grid", val, lookup[grade][key], 2e-11)
for file, expected in [
  ("wages_mean.svg", ["robust", "robust_lower", "robust_upper"]),
  ("wages_se.svg", ["classic_se", "robust_se", "cluster_se"]),
]:
  svg = ET.parse(file).getroot()
  meta = svg.attrib
  x0, x1, y0, y1 = [float(meta[f"data-{k}"]) for k in ("x-min", "x-max", "y-min", "y-max")]
  width, height, left, top = [float(meta[f"data-plot-{k}"]) for k in ("width", "height", "left", "top")]
  keys = []
  for path in svg.iter():
    if path.get("class") != "line-series":
      continue
    key = path.get("data-variable")
    keys.append(key)
    assert list(map(int, path.get("data-row-indices").split(","))) == list(range(14))
    points = re.findall(r"[ML]([^ ]+) ([^ML]+)", path.get("d"))
    for row, (px, py) in zip(grid, points, strict=True):
      check("pixels", px, left + width * (float(row["educatn"])-x0)/(x1-x0), 2e-10)
      check("pixels", py, top + height * (y1-float(lookup[int(row["educatn"])][key]))/(y1-y0), 2e-10)
  assert keys == expected
assert count["predictions"] == 3540 and count["pixels"] == 168
for key in count:
  print(f"{key}: {count[key]}, max abs error {maximum[key]:.4g}")
