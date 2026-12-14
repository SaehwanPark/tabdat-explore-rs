"""Check the PSID sample, local regression and plotted confidence limits."""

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
assert len(events) == 23 and not any(e.get("error") for e in events)
training = read("local_observed.csv", 177)
obs = read("local_obs_ref.csv", 177)
data = read("local_grid.csv", 100)
grid = read("local_grid_ref.csv", 100)
for i, degree, locations, ref in [(5, 1, 177, obs), (8, 0, 100, grid), (9, 1, 100, grid)]:
  assert events[i]["result_type"] == "LpolyResult"
  result = events[i]["data"]
  assert result["bandwidth"] == 3 and result["kernel"] == "epan2" and result["degree"] == degree
  assert result["sample"]["retained_indices"] == list(range(177))
  assert result["observation_count"] == 177
  assert result["sample"]["total_observations"] == (177 if i == 5 else 277)
  assert result["sample"]["dropped_observations"] == (0 if i == 5 else 100)
  assert result["evaluation_rows"] == result["fitted_rows"] == result["se_rows"] == locations
  assert result["empty_windows"] == result["singular_windows"] == 0
  assert result["min_neighbors"] == min(int(r["neighbors"]) for r in ref)
  assert result["max_neighbors"] == max(int(r["neighbors"]) for r in ref)
  assert result["covariance"] == "local_hc1" and result["bias_correction"] is False
  assert result["estimation_state"] == "unchanged"
for actual, row in zip(training, obs, strict=True):
  for k, v in row.items():
    if k in ("source_row", "intnum", "persnum", "educatn", "lnhwage"):
      check("inputs", actual[k], v, 2e-15)
    elif k == "neighbors":
      check("support", actual[k], v, 0)
    else:
      check("observed", actual[k], v, 2e-11)
for actual, row in zip(data, grid, strict=True):
  for k, v in row.items():
    if k in ("n0", "neighbors"):
      check("support", actual[k], v, 0)
    else:
      check("grid", actual[k], v, 2e-11)
for actual, old in zip(data, read("psid_kernel_regression.csv", 100), strict=True):
  check("composition", actual["grade"], old["education_grid"], 2e-15)
  check("composition", actual["n0"], old["neighbors"], 0)
  check("composition", actual["constant"], old["local_mean"], 2e-13)
for file, expected in [
  ("local_compare.svg", ["linear", "constant"]),
  ("local_limits.svg", ["linear", "lower", "upper"]),
  ("local_slope.svg", ["slope"]),
  ("local_n.svg", ["neighbors"]),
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
    assert list(map(int, path.get("data-row-indices").split(","))) == list(range(100))
    points = re.findall(r"[ML]([^ ]+) ([^ML]+)", path.get("d"))
    for row, (px, py) in zip(grid, points, strict=True):
      check("pixels", px, left + width * (float(row["grade"])-x0)/(x1-x0), 2e-10)
      check("pixels", py, top + height * (y1-float(row[key]))/(y1-y0), 2e-10)
  assert keys == expected
assert count == dict(inputs=885, support=377, observed=708, grid=900, pixels=1400, composition=300)
for key in count:
  print(f"{key}: {count[key]}, max abs error {maximum[key]:.4g}")
