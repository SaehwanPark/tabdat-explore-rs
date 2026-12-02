"""Check Figure 7.2 against independent null pivots and the native SVG geometry."""

import csv
import math
from pathlib import Path
import re
import shutil
import statistics
import subprocess
import xml.etree.ElementTree as ET

HERE = Path(__file__).resolve().parent


def load_csv(path):
  with path.open(newline="") as stream:
    return list(csv.DictReader(stream))


def close(actual, expected, label, tolerance):
  if not math.isclose(float(actual), expected, rel_tol=0.0, abs_tol=tolerance):
    raise ValueError(f"{label}: {actual} differs from {expected}")


def render(shell, native, mode):
  output = native / f"figure_{mode}"
  output.mkdir()
  shutil.copyfile(native / "replicates.csv", output / "replicates.csv")
  subprocess.run(
    [str(shell), f"--{mode}", "-f", str(HERE / "density.td")],
    cwd=output, check=True, capture_output=True, text=True,
  )
  return output


def check_svg(path, grid):
  svg = ET.parse(path).getroot()
  lines = [mark for mark in svg.iter() if mark.get("class") == "line-series"]
  if [mark.get("data-variable") for mark in lines] != ["kde", "standard_normal"]:
    raise ValueError("unexpected Figure 7.2 line variables")
  left, top, width, height = [float(svg.attrib[f"data-plot-{name}"]) for name in ("left", "top", "width", "height")]
  xmin, xmax, ymin, ymax = [float(svg.attrib[f"data-{name}"]) for name in ("x-min", "x-max", "y-min", "y-max")]
  for line in lines:
    field = line.attrib["data-variable"]
    x_values = [float(row["wald_value"]) for row in grid]
    y_values = [float(row[field]) for row in grid]
    if x_values != [float(word) for word in line.attrib["data-x-values"].split(",")]:
      raise ValueError("unexpected Figure 7.2 line x metadata")
    if y_values != [float(word) for word in line.attrib["data-y-values"].split(",")]:
      raise ValueError("unexpected Figure 7.2 line y metadata")
    moves = re.findall(r"([ML])([^ ]+) ([^ML]+)", line.attrib["d"])
    if [move[0] for move in moves] != ["M"] + ["L"] * (len(grid) - 1):
      raise ValueError("unexpected Figure 7.2 path")
    for (_, px, py), x, y in zip(moves, x_values, y_values, strict=True):
      close(px, left + width * (x - xmin) / (xmax - xmin), f"{field} x pixel", 1e-8)
      close(py, top + height * (1 - (y - ymin) / (ymax - ymin)), f"{field} y pixel", 1e-8)


def verify_density(shell, native, reference):
  text = render(shell, native, "text")
  json = render(shell, native, "json")
  for name in ("density.csv", "figure_7_2.svg"):
    if (text / name).read_bytes() != (json / name).read_bytes():
      raise ValueError(f"{name} differs across output modes")

  grid = load_csv(text / "density.csv")
  if len(grid) != 121 or list(grid[0]) != ["wald_value", "kde", "standard_normal", "bandwidth"]:
    raise ValueError("unexpected Figure 7.2 grid")
  pivots = [float(row["wald"]) for row in load_csv(reference / "replicates.csv")
            if row["stage"] == "null" and row["status"] == "ok"]
  q1, _, q3 = statistics.quantiles(pivots, n=4, method="inclusive")
  sd = statistics.stdev(pivots)
  scale = min(sd, (q3 - q1) / 1.349) if q3 > q1 else sd
  bandwidth = 0.9 * scale / len(pivots)**0.2
  normalizer = 3 / (4 * math.sqrt(5) * bandwidth * len(pivots))
  max_error = 0.0
  for index, row in enumerate(grid, start=-60):
    x = index / 20
    kde = normalizer * math.fsum(max(0.0, 1 - ((x - v) / bandwidth)**2 / 5) for v in pivots)
    normal = math.exp(-0.5 * x*x) / math.sqrt(2 * math.pi)
    for field, expected in zip(row, (x, kde, normal, bandwidth), strict=True):
      max_error = max(max_error, abs(float(row[field]) - expected))
      close(row[field], expected, field, 2e-8)
  check_svg(text / "figure_7_2.svg", grid)
  print(f"PASS: 484 density fields and 242 SVG vertices; max independent discrepancy {max_error:.3g}")
