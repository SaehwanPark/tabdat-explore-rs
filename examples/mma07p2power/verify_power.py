#!/usr/bin/env python3
"""Independently audit the Chapter 7 asymptotic Wald power curve."""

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
AUTHOR_SHA256 = {
  "mma07p2power.do": "66d8ebb78b626f14db7906264081278663097cc1d4b3f2a6845c0d630110518a",
  "mma07p2power.txt": "81128b5653b42405901db1d65f8b3ec5db91d7d4f382605d702b1b71fdb6fa7d",
}
POWER_FIELDS = ("noncentrality", "power01", "power05", "power10")
CRITICAL_FIELDS = ("alpha", "critical_value")
ARTIFACTS = ("power.csv", "critical.csv", "figure_7_1.svg")


def rows(path):
  with path.open(newline="") as stream:
    return list(csv.DictReader(stream))


def close(actual, expected, label, tolerance=3e-12):
  actual, expected = float(actual), float(expected)
  if not math.isfinite(actual) or not math.isfinite(expected) or abs(actual - expected) > tolerance * (1 + abs(expected)):
    raise ValueError(f"{label}: {actual!r} != {expected!r}")


def source_audit(author):
  for name, digest in AUTHOR_SHA256.items():
    path = author / name
    if not path.is_file() or hashlib.sha256(path.read_bytes()).hexdigest() != digest:
      raise ValueError(f"{name}: author SHA-256 mismatch")
  program = (author / "mma07p2power.do").read_text(errors="replace")
  for fact in ("set obs 201", "gen lamda = 0.1*(_n-1)", "invchi2tail(df,alpha)", "nchi2(df,lamda,criticalvalue)", "line power10 lamda"):
    if fact not in program:
      raise ValueError(f"author source fact missing: {fact}")
  return (author / "mma07p2power.txt").read_text(errors="replace")


def schema(path, fields):
  data = rows(path)
  if not data or tuple(data[0]) != fields:
    raise ValueError(f"{path.name}: schema changed")
  return data


def compare_csv(native, reference):
  power = schema(native / "power.csv", POWER_FIELDS)
  ref_power = schema(reference / "power.csv", POWER_FIELDS)
  critical = schema(native / "critical.csv", CRITICAL_FIELDS)
  ref_critical = schema(reference / "critical.csv", CRITICAL_FIELDS)
  if len(power) != 201 or len(ref_power) != 201 or len(critical) != 3 or len(ref_critical) != 3:
    raise ValueError("power/critical row counts changed")
  if [float(row["noncentrality"]) for row in power] != [i / 10 for i in range(201)]:
    raise ValueError("noncentrality grid changed")
  if [float(row["alpha"]) for row in critical] != [.01, .05, .10]:
    raise ValueError("critical alpha order changed")
  maximum = 0.0
  for index, (row, ref) in enumerate(zip(power, ref_power), 1):
    for field in POWER_FIELDS:
      close(row[field], ref[field], f"power row {index} {field}")
      maximum = max(maximum, abs(float(row[field]) - float(ref[field])))
  for index, (row, ref) in enumerate(zip(critical, ref_critical), 1):
    for field in CRITICAL_FIELDS:
      close(row[field], ref[field], f"critical row {index} {field}")
  return power, critical, maximum


def author_summary(log, power):
  expected = {}
  for name in ("power01", "power05", "power10"):
    match = re.search(rf"^\s*{name}\s*\|\s*201\s+([.\d-]+)\s+([.\d-]+)\s+([.\d-]+)\s+([.\d-]+)\s*$", log, re.MULTILINE)
    if not match:
      raise ValueError(f"historical summary missing for {name}")
    expected[name] = tuple(float(value) for value in match.groups())
  table = {name: [float(row[name]) for row in power] for name in ("power01", "power05", "power10")}
  differences = []
  for name in expected:
    values = table[name]
    actual = (sum(values) / len(values), math.sqrt(sum((value - sum(values) / len(values)) ** 2 for value in values) / (len(values) - 1)), min(values), max(values))
    differences.extend(abs(a - e) for a, e in zip(actual, expected[name], strict=True))
  for ncp, expected_values in ((0, (.01, .05, .10)), (5, (.3670189, .6087795, .7228636)), (10, (.7212129, .8853791, .9354209)), (20, (.9710402, .9940005, .9976528))):
    row = power[ncp * 10]
    differences.extend(abs(float(row[field]) - value) for field, value in zip(POWER_FIELDS[1:], expected_values, strict=True))
  if max(differences) > 2e-7:
    raise ValueError(f"historical displayed values differ beyond source rounding: {max(differences)}")
  return max(differences)


def pixel(root, x, y):
  attrs = root.attrib
  return (float(attrs["data-plot-left"]) + float(attrs["data-plot-width"]) * (x - float(attrs["data-x-min"])) / (float(attrs["data-x-max"]) - float(attrs["data-x-min"])),
          float(attrs["data-plot-top"]) + float(attrs["data-plot-height"]) * (1 - (y - float(attrs["data-y-min"])) / (float(attrs["data-y-max"]) - float(attrs["data-y-min"]))))


def check_svg(path, power):
  root = ET.parse(path).getroot(); attrs = root.attrib
  if (attrs.get("width"), attrs.get("height"), attrs.get("viewBox"), attrs.get("role")) != ("900", "660", "0 0 900 660", "img"):
    raise ValueError("power figure canvas metadata changed")
  if attrs.get("data-candidate-rows") != "201" or attrs.get("data-coordinate-precision") != "float64":
    raise ValueError("power figure candidate metadata changed")
  values = {field: [float(row[field]) for row in power] for field in POWER_FIELDS}
  lines = [element for element in root.iter() if element.attrib.get("class") == "line-series"]
  if [line.attrib.get("data-variable") for line in lines] != ["power10", "power05", "power01"]:
    raise ValueError("power figure line order changed")
  number = r"[+-]?(?:\d+(?:\.\d*)?|\.\d+)(?:[eE][+-]?\d+)?"
  vertices = 0
  for line, name in zip(lines, ("power10", "power05", "power01"), strict=True):
    line_attrs = line.attrib
    if list(map(int, line_attrs["data-row-indices"].split(","))) != list(range(201)):
      raise ValueError(f"{name} row order changed")
    xs = [float(value) for value in line_attrs["data-x-values"].split(",")]
    ys = [float(value) for value in line_attrs["data-y-values"].split(",")]
    if list(zip(xs, ys, strict=True)) != list(zip(values["noncentrality"], values[name], strict=True)):
      raise ValueError(f"{name} embedded data changed")
    tokens = re.findall(rf"([ML])\s*({number})\s+({number})", line_attrs["d"])
    if len(tokens) != 201 or not re.fullmatch(rf"(?:[ML]\s*{number}\s+{number}\s*)+", line_attrs["d"]):
      raise ValueError(f"{name} path geometry changed")
    for index, ((command, px, py), x, y) in enumerate(zip(tokens, xs, ys, strict=True)):
      if command != ("M" if index == 0 else "L"):
        raise ValueError(f"{name} path disconnected")
      expected_px, expected_py = pixel(root, x, y)
      if abs(float(px) - expected_px) > 1e-8 or abs(float(py) - expected_py) > 1e-8:
        raise ValueError(f"{name} pixel differs at {index}")
      vertices += 1
  marks = [element for element in root.iter() if element.attrib.get("class") == "scatter-point"]
  if len(marks) != 1:
    raise ValueError("power figure marker count changed")
  mark = marks[0].attrib
  if mark.get("data-row-index") != "0" or mark.get("data-x-variable") != "noncentrality" or mark.get("data-y-variable") != "rejection_probability":
    raise ValueError("power figure marker metadata changed")
  close(mark["data-x"], values["noncentrality"][0], "power marker x", 1e-12)
  close(mark["data-y"], values["power10"][0], "power marker y", 1e-12)
  expected_px, expected_py = pixel(root, values["noncentrality"][0], values["power10"][0])
  if abs(float(mark["cx"]) - expected_px) > 1e-8 or abs(float(mark["cy"]) - expected_py) > 1e-8:
    raise ValueError("power marker pixel changed")
  return vertices


def invoke_native(binary, output):
  return subprocess.run([str(binary), str(output)], capture_output=True, text=True)


def invoke_plot(shell, directory, mode):
  captured = directory / ("plot.jsonl" if mode == "--json" else "plot.txt")
  with captured.open("w") as stream:
    subprocess.run([str(shell), mode, "-f", str(HERE / "power.td")], cwd=directory, stdout=stream, check=True)


def controls(binary, author, root):
  occupied = root / "occupied"; occupied.mkdir()
  sentinel = occupied / "sentinel.txt"; sentinel.write_text("preserve\n")
  result = invoke_native(binary, occupied)
  if result.returncode == 0 or "already exists" not in result.stdout + result.stderr or sentinel.read_text() != "preserve\n":
    raise ValueError("occupied output was not preserved")
  if any((occupied / name).exists() for name in ("power.csv", "critical.csv")):
    raise ValueError("occupied output received artifacts")
  invalid = root / "invalid_file"; invalid.write_text("not a directory\n")
  result = invoke_native(binary, invalid)
  if result.returncode == 0 or invalid.read_text() != "not a directory\n":
    raise ValueError("invalid output path did not fail safely")


def main():
  parser = argparse.ArgumentParser(description=__doc__)
  parser.add_argument("binary", type=Path); parser.add_argument("shell", type=Path); parser.add_argument("author_directory", type=Path); parser.add_argument("fresh_output_directory", type=Path)
  args = parser.parse_args()
  binary, shell, author, output = args.binary.resolve(), args.shell.resolve(), args.author_directory.resolve(), args.fresh_output_directory.resolve()
  if output.exists():
    raise ValueError(f"fresh output directory already exists: {output}")
  log = source_audit(author)
  result = invoke_native(binary, output)
  if result.returncode != 0:
    raise RuntimeError(result.stderr or result.stdout)
  reference = output / "reference"
  subprocess.run(["Rscript", str(HERE / "reference.R"), str(author), str(reference)], check=True)
  power, critical, maximum = compare_csv(output, reference)
  historical = author_summary(log, power)
  invoke_plot(shell, output, "--json")
  text = output / "text"; text.mkdir(); shutil.copyfile(output / "power.csv", text / "power.csv"); invoke_plot(shell, text, "--text")
  if (output / "figure_7_1.svg").read_bytes() != (text / "figure_7_1.svg").read_bytes():
    raise ValueError("JSON/text figure bytes differ")
  vertices = check_svg(output / "figure_7_1.svg", power)
  controls(binary, author, output)
  print(f"PASS: 201 independent R power rows, 3 critical values, {vertices} SVG vertices/marker pixels, JSON/text byte identity and occupied/invalid guards; max R discrepancy {maximum:.3g}, historical displayed discrepancy {historical:.3g}")


if __name__ == "__main__":
  main()
