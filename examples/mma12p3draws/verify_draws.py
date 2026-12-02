#!/usr/bin/env python3
"""Audit the Chapter 12 inverse-transform and envelope figures."""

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
ARTIFACTS = ("inverse_summary.csv", "inverse_grid.csv", "envelope_grid.csv", "figure_12_2.svg", "figure_12_3.svg")
SUMMARY_FIELDS = ("uniform_value", "exponential_quantile", "displayed_quantile", "cdf_at_displayed_quantile")
INVERSE_FIELDS = ("x", "cdf")
ENVELOPE_FIELDS = ("x", "target_density", "envelope", "acceptance_ratio")
AUTHOR_SHA256 = {
  "mma12p3draws.do": "90c2582d6b6e85371952859426091719e8af97a655399c4f585ccd15810835ed",
  "mma12p3draws.txt": "b06c30412a870a5786be48a27e6f4ec8ca778bcd72d42cfb61f8728c9581ccb0",
}


def rows(path):
  with path.open(newline="") as stream:
    return list(csv.DictReader(stream))


def close(actual, expected, label, tolerance=2e-10):
  actual, expected = float(actual), float(expected)
  if not math.isfinite(actual) or not math.isfinite(expected) or abs(actual - expected) > tolerance * (1 + abs(expected)):
    raise ValueError(f"{label}: {actual!r} != {expected!r}")


def source_audit(author):
  for name, digest in AUTHOR_SHA256.items():
    path = author / name
    if not path.is_file() or hashlib.sha256(path.read_bytes()).hexdigest() != digest:
      raise ValueError(f"{name}: author SHA-256 mismatch")
  program = (author / "mma12p3draws.do").read_text(errors="replace")
  for fact in ("set obs 100", "gen x = 0.05*_n", "gen uniformdraw = 0.64", "set obs 101", "1.5*normden(x-4)+0.005"):
    if fact not in program:
      raise ValueError(f"author source fact missing: {fact}")
  return (author / "mma12p3draws.txt").read_text(errors="replace")


def expected_values(reference):
  summary = rows(reference / "inverse_summary.csv")
  inverse = rows(reference / "inverse_grid.csv")
  envelope = rows(reference / "envelope_grid.csv")
  if len(summary) != 1 or list(summary[0]) != list(SUMMARY_FIELDS):
    raise ValueError("R inverse summary schema changed")
  if list(inverse[0]) != list(INVERSE_FIELDS) or len(inverse) != 100:
    raise ValueError("R inverse grid schema changed")
  if list(envelope[0]) != list(ENVELOPE_FIELDS) or len(envelope) != 101:
    raise ValueError("R envelope grid schema changed")
  close(summary[0]["uniform_value"], .64, "uniform draw", 1e-14)
  close(summary[0]["exponential_quantile"], -math.log(1 - .64), "exponential quantile", 1e-14)
  close(summary[0]["displayed_quantile"], 1.02, "displayed quantile", 1e-14)
  close(summary[0]["cdf_at_displayed_quantile"], 1 - math.exp(-1.02), "displayed CDF", 1e-14)
  for index, row in enumerate(inverse, 1):
    close(row["x"], index / 20, f"inverse x {index}", 1e-14)
    close(row["cdf"], 1 - math.exp(-index / 20), f"inverse cdf {index}", 2e-14)
  for index, row in enumerate(envelope, 1):
    x = index / 10 - .05
    target = math.exp(-.5 * (x - 4) ** 2) / math.sqrt(2 * math.pi)
    for field, value in (("x", x), ("target_density", target), ("envelope", 1.5 * target + .005),
                         ("acceptance_ratio", target / (1.5 * target + .005))):
      close(row[field], value, f"envelope {index} {field}", 2e-14)
  return summary, inverse, envelope


def compare_csv(work, reference):
  for name, fields in (("inverse_summary.csv", SUMMARY_FIELDS), ("inverse_grid.csv", INVERSE_FIELDS), ("envelope_grid.csv", ENVELOPE_FIELDS)):
    actual, expected = rows(work / name), rows(reference / name)
    if len(actual) != len(expected) or list(actual[0]) != list(fields):
      raise ValueError(f"{name}: schema or count changed")
    for index, (row, ref) in enumerate(zip(actual, expected), 1):
      for field in fields:
        close(row[field], ref[field], f"{name} row {index} {field}", 3e-12)


def pixel(root, x, y):
  attrs = root.attrib
  return (float(attrs["data-plot-left"]) + float(attrs["data-plot-width"]) * (x - float(attrs["data-x-min"])) / (float(attrs["data-x-max"]) - float(attrs["data-x-min"])),
          float(attrs["data-plot-top"]) + float(attrs["data-plot-height"]) * (1 - (y - float(attrs["data-y-min"])) / (float(attrs["data-y-max"]) - float(attrs["data-y-min"]))))


def check_svg(path, series, expected_points, marker, expected_candidate_rows, row_orders=None):
  root = ET.parse(path).getroot(); attrs = root.attrib
  if (attrs.get("width"), attrs.get("height"), attrs.get("viewBox"), attrs.get("role")) != ("900", "660", "0 0 900 660", "img"):
    raise ValueError(f"{path}: canvas metadata changed")
  if attrs.get("data-candidate-rows") != str(expected_candidate_rows) or attrs.get("data-coordinate-precision") != "float64":
    raise ValueError(f"{path}: candidate metadata changed")
  lines = [element for element in root.iter() if element.attrib.get("class") == "line-series"]
  if [element.attrib.get("data-variable") for element in lines] != list(series):
    raise ValueError(f"{path}: line series changed")
  number = r"[+-]?(?:\d+(?:\.\d*)?|\.\d+)(?:[eE][+-]?\d+)?"
  vertices = 0
  for line, name in zip(lines, series, strict=True):
    line_attrs = line.attrib
    expected_indices = (row_orders or {}).get(name, list(range(len(expected_points[name]))))
    if list(map(int, line_attrs["data-row-indices"].split(","))) != expected_indices:
      raise ValueError(f"{path}: {name} row order changed")
    xs, ys = ([float(value) for value in line_attrs[key].split(",")] for key in ("data-x-values", "data-y-values"))
    points = expected_points[name]
    if list(zip(xs, ys, strict=True)) != points:
      raise ValueError(f"{path}: {name} embedded data changed")
    tokens = re.findall(rf"([ML])\s*({number})\s+({number})", line_attrs["d"])
    if len(tokens) != len(points) or not re.fullmatch(rf"(?:[ML]\s*{number}\s+{number}\s*)+", line_attrs["d"]):
      raise ValueError(f"{path}: {name} path syntax or vertex count changed")
    for index, ((command, px, py), (x, y)) in enumerate(zip(tokens, points, strict=True)):
      if command != ("M" if index == 0 else "L"):
        raise ValueError(f"{path}: {name} path disconnected")
      expected_px, expected_py = pixel(root, x, y)
      if abs(float(px) - expected_px) > 1e-8 or abs(float(py) - expected_py) > 1e-8:
        raise ValueError(f"{path}: {name} pixel differs at {index}")
      vertices += 1
  marks = [element for element in root.iter() if element.attrib.get("class") == "scatter-point"]
  if len(marks) != 1:
    raise ValueError(f"{path}: expected one scatter marker")
  mark_attrs = marks[0].attrib
  for key, value in marker.items():
    if key in ("cx", "cy"):
      if abs(float(mark_attrs[key]) - value) > 1e-8:
        raise ValueError(f"{path}: marker pixel changed")
    elif key in ("data-x", "data-y", "data-display-y"):
      close(mark_attrs[key], value, f"{path}: marker {key}", 1e-12)
    elif mark_attrs.get(key) != value:
      raise ValueError(f"{path}: marker {key} changed")
  return vertices


def audit_figures(work, inverse, envelope, summary):
  q = float(summary[0]["exponential_quantile"]); u = .64
  inverse_rows = [(float(row["x"]), float(row["cdf"])) for row in inverse]
  cdf = inverse_rows[:20] + [(q, u), (q, u)] + inverse_rows[20:]
  uniform = [(x, u) for x, _ in cdf]
  quantile = [(q, 0.0), (q, 1.0)]
  inv_root = ET.parse(work / "figure_12_2.svg").getroot()
  inv_marker_x, inv_marker_y = pixel(inv_root, q, u)
  first = check_svg(work / "figure_12_2.svg", ("cdf", "uniform_guide", "quantile_guide"),
                    {"cdf": cdf, "uniform_guide": uniform, "quantile_guide": quantile},
                    {"data-row-index": "20", "data-x-variable": "x", "data-y-variable": "probability",
                     "data-x": q, "data-y": u, "data-display-y": u, "cx": inv_marker_x, "cy": inv_marker_y}, 102,
                    {"quantile_guide": [20, 21]})
  envelope_rows = [(float(row["x"]), float(row["target_density"])) for row in envelope]
  envelope_line = [(float(row["x"]), float(row["envelope"])) for row in envelope]
  env_root = ET.parse(work / "figure_12_3.svg").getroot()
  env_marker_x, env_marker_y = pixel(env_root, envelope_rows[0][0], envelope_rows[0][1])
  second = check_svg(work / "figure_12_3.svg", ("target_density", "envelope"),
                     {"target_density": envelope_rows, "envelope": envelope_line},
                     {"data-row-index": "0", "data-x-variable": "x", "data-y-variable": "density",
                      "data-x": envelope_rows[0][0], "data-y": envelope_rows[0][1],
                      "data-display-y": envelope_rows[0][1], "cx": env_marker_x, "cy": env_marker_y}, 101)
  return first + second


def run(binary, directory, mode):
  output = directory / ("native.jsonl" if mode == "--json" else "native.txt")
  with output.open("w") as stream:
    subprocess.run([str(binary), mode, "-f", str(HERE / "draws.td")], cwd=directory, stdout=stream, check=True)
  return output


def controls(binary, root):
  occupied = root / "occupied"; occupied.mkdir(); shutil.copyfile(HERE / "inverse_draw.csv", occupied / "inverse_draw.csv")
  sentinel = occupied / "inverse_summary.csv"; sentinel.write_text("preserve\n")
  result = subprocess.run([str(binary), "--json", "-f", str(HERE / "draws.td")], cwd=occupied, capture_output=True, text=True)
  if result.returncode == 0 or "already exists" not in result.stdout + result.stderr or sentinel.read_text() != "preserve\n":
    raise ValueError("occupied first output was not preserved")
  if any((occupied / name).exists() for name in ARTIFACTS[1:]):
    raise ValueError("occupied first output published later artifacts")
  invalid_values = ("0", "1", "NaN", "Inf", "not-a-number", "0\n0.5\n", "")
  for index, value in enumerate(invalid_values):
    invalid = root / f"invalid_{index}"; invalid.mkdir(); (invalid / "inverse_draw.csv").write_text("uniform_value\n" + value + ("\n" if value else ""))
    result = subprocess.run([str(binary), "--json", "-f", str(HERE / "draws.td")], cwd=invalid, capture_output=True, text=True)
    if result.returncode == 0 or "uniform" not in result.stdout + result.stderr:
      raise ValueError(f"invalid uniform case {value!r} did not fail")
    if any((invalid / name).exists() for name in ARTIFACTS):
      raise ValueError("invalid uniform created artifacts")
  for index, value in enumerate(("1e-20", "0.9999999999999999")):
    valid = root / f"valid_edge_{index}"; valid.mkdir(); (valid / "inverse_draw.csv").write_text("uniform_value\n" + value + "\n")
    result = subprocess.run([str(binary), "--json", "-f", str(HERE / "draws.td")], cwd=valid, capture_output=True, text=True, check=True)
    summary = rows(valid / "inverse_summary.csv")[0]
    quantile = -math.log1p(-float(value))
    actual = float(summary["exponential_quantile"])
    if not math.isclose(actual, quantile, rel_tol=2e-14, abs_tol=0.0):
      raise ValueError(f"edge quantile {value}: {actual!r} != {quantile!r}")


def main():
  parser = argparse.ArgumentParser(description=__doc__)
  parser.add_argument("binary", type=Path); parser.add_argument("author_directory", type=Path); parser.add_argument("fresh_output_directory", type=Path)
  args = parser.parse_args(); binary, author, output = args.binary.resolve(), args.author_directory.resolve(), args.fresh_output_directory.resolve()
  if output.exists():
    raise ValueError(f"fresh output directory already exists: {output}")
  source_log = source_audit(author); output.mkdir(); shutil.copyfile(HERE / "inverse_draw.csv", output / "inverse_draw.csv")
  reference = output / "reference"; subprocess.run(["Rscript", str(HERE / "reference.R"), str(output / "inverse_draw.csv"), str(reference)], check=True)
  run(binary, output, "--json")
  text = output / "text"; text.mkdir(); shutil.copyfile(output / "inverse_draw.csv", text / "inverse_draw.csv"); run(binary, text, "--text")
  for name in ARTIFACTS:
    if (output / name).read_bytes() != (text / name).read_bytes():
      raise ValueError(f"{name} differs between JSON and text modes")
  summary, inverse, envelope = expected_values(reference); compare_csv(output, reference)
  native_summary, native_inverse, native_envelope = rows(output / "inverse_summary.csv"), rows(output / "inverse_grid.csv"), rows(output / "envelope_grid.csv")
  vertices = audit_figures(output, native_inverse, native_envelope, native_summary); controls(binary, output)
  if "Inverse Transformation Method" not in source_log and "MMA12P3DRAWS" not in source_log:
    raise ValueError("author log identity missing")
  print(f"PASS: inverse summary, 100/101 exact grid rows, {vertices} SVG line vertices and marker pixels, "
        "JSON/text byte identity, and invalid/occupied guards")


if __name__ == "__main__":
  main()
