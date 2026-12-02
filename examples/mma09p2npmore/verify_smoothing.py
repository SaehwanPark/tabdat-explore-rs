#!/usr/bin/env python3
"""Independently audit the Chapter 9 generated-data smoothing workflow."""

import argparse
import csv
import hashlib
import math
from pathlib import Path
import re
import shutil
import subprocess
import xml.etree.ElementTree as ET


HERE = Path(__file__).resolve().parent
OBS = 100
AUTHOR_SHA256 = {
  "mma09p2npmore.asc": "9264141e1ce5ab3e02faafd205833273821233691d90f44020d5ddfecf50b6b6",
  "mma09p2npmore.do": "31768017ea2e24c0b8e681e5031bc1aed3ad14407b2827bb223285ec8c197746",
  "mma09p2npmore.txt": "5a8b4548bf926bb648baf4da7391f986ad89635b758cf4e2e5c1ac9348304a37",
}
SOURCE_FIELDS = ("source_row", "y", "x")
SMOOTH_FIELDS = ("source_row", "y", "x", "knn_5", "knn_25", "uniform_12", "linear_fit", "cubic_fit", "lowess_25", "lowess_difference", "cubic_difference", "neighbors_5", "neighbors_25")
ARTIFACTS = ("smoothing.csv", "moving_averages.svg", "lowess_fit.svg", "derivatives.svg")
SVG_SPECS = {
  "moving_averages.svg": (("knn_5", "linear_fit", "knn_25"), ("y",), OBS),
  "lowess_fit.svg": (("lowess_25", "cubic_fit"), ("y",), OBS),
  "derivatives.svg": (("lowess_difference", "cubic_difference"), ("lowess_difference",), OBS - 1),
}
NUMBER = r"[+-]?(?:\d+(?:\.\d*)?|\.\d+)(?:[eE][+-]?\d+)?"


def rows(path):
  with path.open(newline="") as stream:
    return list(csv.DictReader(stream))


def close(actual, expected, label, abs_tol=5e-8, rel_tol=1e-10):
  actual, expected = float(actual), float(expected)
  if not math.isfinite(actual) or not math.isfinite(expected) or abs(actual - expected) > abs_tol + rel_tol * abs(expected):
    raise ValueError(f"{label}: {actual!r} != {expected!r}")


def schema(path, fields):
  data = rows(path)
  if not data or tuple(data[0]) != fields:
    raise ValueError(f"{path.name}: schema changed")
  return data


def source_audit(author):
  for name, digest in AUTHOR_SHA256.items():
    path = author / name
    if not path.is_file() or hashlib.sha256(path.read_bytes()).hexdigest() != digest:
      raise ValueError(f"{name}: author SHA-256 mismatch")
  program = (author / "mma09p2npmore.do").read_text(errors="replace")
  for fact in ("set seed 10101", "set obs 100", "outfile y x using", "bwidth(0.05)", "bwidth(0.25)", "dydxlowess"):
    if fact not in program:
      raise ValueError(f"author source fact missing: {fact}")
  source = []
  for line in (author / "mma09p2npmore.asc").read_text(encoding="ascii").splitlines():
    values = line.split()
    if len(values) != 2:
      raise ValueError("author source schema changed")
    source.append((values[0], values[1]))
  if len(source) != OBS or any(not math.isfinite(float(y)) or not math.isfinite(float(x)) for y, x in source):
    raise ValueError("author source sample changed")
  return source, (author / "mma09p2npmore.txt").read_text(errors="replace")


def write_sample(path, source):
  with path.open("w", newline="") as stream:
    writer = csv.writer(stream, lineterminator="\n")
    writer.writerow(SOURCE_FIELDS)
    for index, (y, x) in enumerate(source, 1):
      writer.writerow((index, y, x))


def check_smoothing(path, source):
  data = schema(path, SMOOTH_FIELDS)
  if len(data) != OBS:
    raise ValueError("smoothing row count changed")
  for index, (row, (y_token, x_token)) in enumerate(zip(data, source, strict=True), 1):
    if int(row["source_row"]) != index or float(row["y"]) != float(y_token) or float(row["x"]) != float(x_token):
      raise ValueError(f"source key changed at row {index}")
    for field, radius in (("neighbors_5", 2), ("neighbors_25", 12)):
      count = min(OBS, index + radius) - max(1, index - radius) + 1
      if int(row[field]) != count:
        raise ValueError(f"{field} changed at row {index}")
    close(row["uniform_12"], row["knn_25"], f"rectangular kernel row {index}", 2e-10, 1e-12)
    if index == 1:
      if row["lowess_difference"] or row["cubic_difference"]:
        raise ValueError("the first observation has no backward difference")
      continue
    prior = data[index - 2]
    for difference, fit in (("lowess_difference", "lowess_25"), ("cubic_difference", "cubic_fit")):
      expected = (float(row[fit]) - float(prior[fit])) / (float(row["x"]) - float(prior["x"]))
      close(row[difference], expected, f"{difference} row {index}", 1e-11, 1e-11)
  return data


def compare_reference(native, reference):
  actual, expected = schema(native, SMOOTH_FIELDS), schema(reference, SMOOTH_FIELDS)
  if len(actual) != len(expected): raise ValueError("R row count differs")
  for index, (left, right) in enumerate(zip(actual, expected), 1):
    for field in SMOOTH_FIELDS:
      if field == "source_row":
        if int(left[field]) != int(right[field]): raise ValueError(f"reference row {index} source order differs")
      elif left[field] == "" or right[field] == "":
        if left[field] != right[field]: raise ValueError(f"reference row {index} {field} blankness differs")
      elif field in ("neighbors_5", "neighbors_25"):
        if int(left[field]) != int(right[field]): raise ValueError(f"reference row {index} {field} differs")
      else:
        close(left[field], right[field], f"reference row {index} {field}", 1e-11, 1e-11)


def check_svg(path, table):
  root = ET.parse(path).getroot(); attrs = root.attrib; name = path.name
  series, mark_series, mark_count = SVG_SPECS[name]
  if attrs.get("width") != "900" or attrs.get("height") != "660" or attrs.get("viewBox") != "0 0 900 660":
    raise ValueError(f"{name}: viewport changed")
  if attrs.get("data-candidate-rows") != "100" or attrs.get("data-coordinate-precision") != "float64" or attrs.get("data-jitter-y") != "0e0":
    raise ValueError(f"{name}: geometry metadata changed")
  xs = [float(row["x"]) for row in table]
  plotted_fields = (("y",) if name != "derivatives.svg" else ()) + series
  values = [float(row[field]) for row in table for field in plotted_fields if row[field] != ""]
  low_x, high_x = min(xs if name != "derivatives.svg" else xs[1:]), max(xs)
  low_y, high_y = min(values), max(values)
  x_padding = (high_x - low_x) * .05; y_padding = (high_y - low_y) * .05
  close(attrs["data-x-min"], low_x - x_padding, f"{name} x min", 2e-12, 2e-12)
  close(attrs["data-x-max"], high_x + x_padding, f"{name} x max", 2e-12, 2e-12)
  close(attrs["data-y-min"], low_y - y_padding, f"{name} y min", 2e-12, 2e-12)
  close(attrs["data-y-max"], high_y + y_padding, f"{name} y max", 2e-12, 2e-12)
  def pixel(x, y):
    return (90 + (x - float(attrs["data-x-min"])) / (float(attrs["data-x-max"]) - float(attrs["data-x-min"])) * 730, 75 + (float(attrs["data-y-max"]) - y) / (float(attrs["data-y-max"]) - float(attrs["data-y-min"])) * 400)
  lines = [element for element in root.iter() if element.attrib.get("class") == "line-series"]
  if [element.attrib.get("data-variable") for element in lines] != list(series): raise ValueError(f"{name}: line series order changed")
  expected_indices = list(range(OBS)) if name != "derivatives.svg" else list(range(1, OBS))
  for element, field in zip(lines, series, strict=True):
    attrs_line = element.attrib
    if [int(value) for value in attrs_line["data-row-indices"].split(",")] != expected_indices: raise ValueError(f"{name}: row indices changed")
    x_values = [float(value) for value in attrs_line["data-x-values"].split(",")]
    y_values = [float(value) for value in attrs_line["data-y-values"].split(",")]
    expected_x = xs if name != "derivatives.svg" else xs[1:]
    expected_y = [float(row[field]) for row in table] if name != "derivatives.svg" else [float(row[field]) for row in table[1:]]
    if len(x_values) != len(expected_x) or len(y_values) != len(expected_y): raise ValueError(f"{name}: line vertex count changed")
    for actual_x, actual_y, expected_xi, expected_yi in zip(x_values, y_values, expected_x, expected_y, strict=True):
      close(actual_x, expected_xi, f"{name} x vertex", 2e-12, 2e-12); close(actual_y, expected_yi, f"{name} y vertex", 2e-10, 2e-12)
    if not re.fullmatch(f"M{NUMBER} {NUMBER}(?:L{NUMBER} {NUMBER}){{{len(expected_x)-1}}}", attrs_line["d"]): raise ValueError(f"{name}: path geometry changed")
    points = re.findall(f"[ML]({NUMBER}) ({NUMBER})", attrs_line["d"])
    for (px, py), expected_xi, expected_yi in zip(points, expected_x, expected_y, strict=True):
      target = pixel(expected_xi, expected_yi)
      if abs(float(px) - target[0]) > .001 or abs(float(py) - target[1]) > .001: raise ValueError(f"{name}: rendered vertex changed")
  marks = [element for element in root.iter() if element.attrib.get("class") == "scatter-point"]
  if len(marks) != mark_count: raise ValueError(f"{name}: raw glyph count changed")
  expected_mark_indices = list(range(OBS)) if name != "derivatives.svg" else list(range(1, OBS))
  mark_field = mark_series[0]
  for element, index in zip(marks, expected_mark_indices, strict=True):
    marker = element.attrib
    if int(marker["data-row-index"]) != index or marker.get("data-x-variable") != "x" or marker.get("data-y-variable") != mark_field: raise ValueError(f"{name}: mark metadata changed")
    expected_y = float(table[index]["y"] if mark_field == "y" else table[index][mark_field])
    close(marker["data-x"], xs[index], f"{name} mark x", 2e-12, 2e-12); close(marker["data-y"], expected_y, f"{name} mark y", 2e-10, 2e-12); close(marker["data-display-y"], expected_y, f"{name} mark display y", 2e-10, 2e-12)
    target = pixel(xs[index], expected_y)
    if abs(float(marker["cx"]) - target[0]) > .001 or abs(float(marker["cy"]) - target[1]) > .001: raise ValueError(f"{name}: rendered mark changed")
  return sum(len(element.attrib["data-x-values"].split(",")) for element in lines), len(marks)


def historical(log, table):
  checks = []
  fields = (("y", "y"), ("ycubic", "cubic_fit"), ("yma5", "knn_5"), ("yknn5", "knn_5"), ("yknn25", "knn_25"), ("pykernreg", "uniform_12"), ("yplowess", "lowess_25"), ("dydxlowess", "lowess_difference"), ("dydxcubic", "cubic_difference"))
  for label, field in fields:
    match = re.findall(rf"^\s*{label}\s+\|\s+(\d+)\s+([-+.\deE]+)\s+([-+.\deE]+)\s+([-+.\deE]+)\s+([-+.\deE]+)\s*$", log, re.MULTILINE)
    if not match: raise ValueError(f"historical {label} summary missing")
    count, mean, sd, minimum, maximum = match[-1]; values = [float(row[field]) for row in table if row[field] != ""]
    if int(count) != len(values): raise ValueError(f"historical {label} count changed")
    observed_mean = math.fsum(values) / len(values)
    observed_sd = math.sqrt(math.fsum((value - observed_mean) ** 2 for value in values) / (len(values) - 1))
    checks.extend((abs(observed_mean - float(mean)), abs(observed_sd - float(sd)), abs(min(values) - float(minimum)), abs(max(values) - float(maximum))))
  return max(checks)


def setup_and_run(binary, directory, source, script):
  directory.mkdir()
  write_sample(directory / "sample.csv", source)
  copied_script = directory / "smoothing.td"; shutil.copy2(script, copied_script)
  return subprocess.run([str(binary), "--text", "-f", str(copied_script)], cwd=directory, capture_output=True, text=True)


def controls(binary, source, script, root):
  occupied = root / "occupied"
  occupied.mkdir()
  write_sample(occupied / "sample.csv", source)
  shutil.copy2(script, occupied / "smoothing.td")
  sentinel = occupied / "smoothing.csv"
  sentinel.write_text("preserve\n")
  command = [str(binary), "--text", "-f", "smoothing.td"]
  result = subprocess.run(command, cwd=occupied, capture_output=True, text=True)
  if result.returncode == 0 or "already exists" not in result.stderr or sentinel.read_text() != "preserve\n":
    raise ValueError("occupied export was not preserved")
  if any((occupied / name).exists() for name in ARTIFACTS[1:]):
    raise ValueError("occupied export published a figure")

  for name, bad_x in (("duplicate-x", source[0][1]), ("missing-x", "")):
    directory = root / name
    directory.mkdir()
    bad_sample = list(source)
    bad_sample[1] = (source[1][0], bad_x)
    write_sample(directory / "sample.csv", bad_sample)
    shutil.copy2(script, directory / "smoothing.td")
    result = subprocess.run(command, cwd=directory, capture_output=True, text=True)
    if result.returncode == 0 or any((directory / name).exists() for name in ARTIFACTS):
      raise ValueError(f"{name} input was accepted")


def replay(binary, source, script, root):
  first, second = root / "replay_a", root / "replay_b"
  for directory in (first, second):
    result = setup_and_run(binary, directory, source, script)
    if result.returncode != 0: raise ValueError(f"replay failed: {result.stderr}")
  for name in ARTIFACTS:
    if (first / name).read_bytes() != (second / name).read_bytes(): raise ValueError(f"replay {name} is not byte-identical")


def main():
  parser = argparse.ArgumentParser(description=__doc__)
  parser.add_argument("binary", type=Path); parser.add_argument("author_directory", type=Path); parser.add_argument("fresh_output_directory", type=Path)
  args = parser.parse_args(); binary, author, output = args.binary.resolve(), args.author_directory.resolve(), args.fresh_output_directory.resolve()
  if output.exists(): raise ValueError(f"fresh output exists: {output}")
  source, log = source_audit(author); script = HERE / "smoothing.td"
  result = setup_and_run(binary, output, source, script)
  if result.returncode != 0: raise RuntimeError(result.stderr or result.stdout)
  table = check_smoothing(output / "smoothing.csv", source)
  reference = output / "reference.csv"; subprocess.run(["Rscript", str(HERE / "reference.R"), str(author / "mma09p2npmore.asc"), str(reference)], check=True)
  compare_reference(output / "smoothing.csv", reference)
  vertices = marks = 0
  for name in ARTIFACTS[1:]:
    current_vertices, current_marks = check_svg(output / name, table); vertices += current_vertices; marks += current_marks
  discrepancy = historical(log, table)
  if discrepancy > 1e-4:
    raise ValueError(f"historical summary discrepancy {discrepancy:.3g} exceeds 0.0001")
  controls(binary, source, script, output)
  replay(binary, source, script, output)
  print(f"PASS: 100 exact source pairs, independent moving averages/OLS/LOWESS/derivatives, R comparison, {vertices} SVG path vertices and {marks} glyphs, replay and malformed/occupied guards; max historical summary discrepancy {discrepancy:.3g}")


if __name__ == "__main__":
  main()
