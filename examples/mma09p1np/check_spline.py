"""Check the PSID sample, natural spline inference and plotted confidence limits."""

import csv
from fractions import Fraction as Q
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
assert len(events) == 40 and not any(e.get("error") for e in events)
data = read("spline_wages.csv", 177)
rows = read("spline_ref.csv", 177)
grid = read("spline_grid.csv", 141)
expected_grid = read("spline_grid_ref.csv", 141)
knots = [8, 10, 12, 14, 16]
generated = [f"grade{j}" for j in range(1, 5)]


def basis(x):
  # Exact definition evaluated at the binary64 coordinate, independently of
  # either library's polynomial or linear-tail algorithm.
  cube = lambda c: max(Q(float(x)) - c, 0)**3
  return [Q(float(x))] + [
    (cube(c) - ((16 - c)*cube(14) - (14 - c)*cube(16))/2)/64
    for c in knots[:-2]
  ]


for index, points in [(7, data), (24, grid)]:
  assert events[index]["result_type"] == "MksplineResult"
  result = events[index]["data"]
  assert result["generated"] == generated and result["source"] == "educatn"
  assert result["knots"] == knots and result["basis"] == "restricted_cubic"
  assert result["normalization"] == "squared_outer_knot_span" and result["tails"] == "linear"
  assert result["finite_rows"] == len(points) and result["missing_rows"] == 0
  assert result["below_first"] == sum(float(r["educatn"]) < 8 for r in points)
  assert result["above_last"] == sum(float(r["educatn"]) > 16 for r in points)
  for r in points:
    for key, v in zip(generated, basis(r["educatn"]), strict=True):
      check("basis", r[key], v, 4e-15)
for model, i in [("curve", 8), ("partial", 12)]:
  fit = events[i]["data"]
  reference = read(model + "_test.csv", 1)[0]
  names = ["intercept"] + generated + (["partner"] if model == "partial" else [])
  df = 177 - len(names)
  assert fit["observation_count"] == int(reference["n"]) == 177
  assert fit["covariance"] == "robust" and fit["df_residual"] == int(reference["df"]) == df
  assert len(names) == int(reference["p"]) and fit["covariance_parameter_names"] == names
  check("fit", fit["r_squared"], reference["r2"], 1e-12)
  check("fit", df * fit["root_mse"]**2, reference["rss"], 1e-12)
  parameters = read(model + "_param.csv", len(names))
  for actual, vc, name, ref in zip(fit["coefficients"], fit["covariance_matrix"],
      names, parameters, strict=True):
    assert actual["name"] == name
    for col, key in [("value", "beta"), ("standard_error", "se"), ("statistic", "stat"), ("p_value", "p")]:
      check("parameters", actual[col], ref[key], 2e-10)
    for value, target in zip(vc, list(ref.values())[4:], strict=True):
      check("covariance", value, target, 2e-10)
  test = events[i+1]["data"]
  assert test["df"] == 3 and test["df_residual"] == df and not test["is_chi2"]
  assert test["constraints"] == [f"{name} = 0" for name in generated[1:]]
  check("curvature", test["statistic"], reference["F"], 2e-10)
  check("curvature", test["p_value"], reference["pvalue"], 2e-12)
  if model == "partial":
    shift = events[14]["data"]
    assert shift["label"] == "partner" and shift["df_residual"] == df and shift["ci_level"] == 95
    for key, col in [("estimate", "beta"), ("standard_error", "se"), ("statistic", "t"),
                     ("p_value", "p"), ("ci_lower", "lower"), ("ci_upper", "upper")]:
      check("shift", shift[key], reference["partner_"+col], 2e-11)

for actual, ref in zip(data, rows, strict=True):
  for i, (key, val) in enumerate(ref.items()):
    check("inputs" if i < 7 else "predictions", actual[key], val, 2e-11 if i >= 7 else 2e-15)
  for stem in ["curve", "at0", "at1"]:
    assert float(actual[stem + "_lower"]) < float(actual[stem]) < float(actual[stem + "_upper"])
for row, ref in zip(grid, expected_grid, strict=True):
  for key, val in ref.items():
    check("grid", row[key], val, 2e-11)
for file, expected in [
  ("spline_profiles.svg", ["married", "other"]),
  ("spline_married.svg", ["married", "married_lower", "married_upper"]),
  ("spline_other.svg", ["other", "other_lower", "other_upper"]),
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
    assert list(map(int, path.get("data-row-indices").split(","))) == list(range(141))
    points = re.findall(r"[ML]([^ ]+) ([^ML]+)", path.get("d"))
    for row, (px, py) in zip(expected_grid, points, strict=True):
      check("pixels", px, left + width * (float(row["educatn"])-x0)/(x1-x0), 2e-10)
      check("pixels", py, top + height * (y1-float(row[key]))/(y1-y0), 2e-10)
  assert keys == expected
assert count == dict(inputs=1239, basis=1272, fit=4, parameters=44, covariance=61,
                     curvature=4, shift=6, predictions=2124, grid=987, pixels=2256)
for key in count:
  print(f"{key}: {count[key]}, max abs error {maximum[key]:.4g}")
