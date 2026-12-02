#!/usr/bin/env python3
"""Audit the Chapter 13 normal-mean Bayes update and Figure 13.1."""

import argparse
import csv
from decimal import Decimal
import hashlib
import json
import math
from pathlib import Path
import re
import shutil
import subprocess
import xml.etree.ElementTree as ET


HERE = Path(__file__).resolve().parent
SUMMARY_FIELDS = (
  "sample_size", "sample_mean", "observation_variance", "prior_mean",
  "prior_variance", "likelihood_variance", "posterior_mean", "posterior_variance",
)
CURVE_FIELDS = ("theta", "likelihood", "prior", "posterior")
ARTIFACTS = ("normal_summary.csv", "normal_curves.csv", "figure_13_1.svg")
AUTHOR_SHA256 = {
  "mma13p1bayesthm.do": "4119dc177c21d8ae8897addb0ca295f8e2a16037547318433647ea3152042d45",
  "mma13p1bayesthm.txt": "31e8e1a5aba5f11e90e359408f12bff3b5496383d18c1a60ad3183d4478a8b2b",
}


def rows(path):
  with path.open(newline="") as stream:
    return list(csv.DictReader(stream))


def near(actual, expected, label, tolerance=2e-9):
  actual, expected = float(actual), float(expected)
  if not math.isfinite(actual) or not math.isfinite(expected) or abs(actual - expected) > tolerance * (1 + abs(expected)):
    raise ValueError(f"{label}: {actual!r} != {expected!r}")


def run_native(binary, directory, mode):
  output = directory / ("native.jsonl" if mode == "--json" else "native.txt")
  with output.open("w") as stream:
    subprocess.run([str(binary), mode, "-f", str(HERE / "normal.td")], cwd=directory,
                   stdout=stream, stderr=subprocess.PIPE, check=True)
  return output


def source_values(author, input_path):
  for name, digest in AUTHOR_SHA256.items():
    path = author / name
    if not path.is_file() or hashlib.sha256(path.read_bytes()).hexdigest() != digest:
      raise ValueError(f"{name}: author SHA-256 mismatch")
  source = (author / "mma13p1bayesthm.do").read_text(errors="replace")
  text = (author / "mma13p1bayesthm.txt").read_text(errors="replace")
  expected = {"nobs": 50, "ybar": 10, "sigmasq": 100, "mu": 5, "tausq": 3}
  for name, value in expected.items():
    match = re.search(rf"\bscalar\s+{name}\s*=\s*([^\s/]+)", source, re.I)
    if not match or float(match[1]) != value:
      raise ValueError(f"author source scalar {name} changed")
  with input_path.open(newline="") as stream:
    actual = list(csv.DictReader(stream))
  if list(actual[0]) != list(SUMMARY_FIELDS[:5]) or len(actual) != 1:
    raise ValueError("normal_prior.csv schema changed")
  for name, value in zip(SUMMARY_FIELDS[:5], (50, 10, 100, 5, 3), strict=True):
    if float(actual[0][name]) != value:
      raise ValueError(f"normal_prior.csv {name} changed")
  scalar_lines = dict((name, float(value)) for name, value in
                      re.findall(r"^\s*(mu1|tau1sq)\s*=\s*([-+.\deE]+)", text, re.M))
  if scalar_lines != {"mu1": 8.0, "tau1sq": 1.2}:
    raise ValueError("author posterior scalar list changed")
  return text


def formulas():
  likelihood_variance, posterior_mean, posterior_variance = 2.0, 8.0, 1.2
  def density(theta, mean, variance):
    return math.exp(-0.5 * ((theta - mean) / math.sqrt(variance)) ** 2) / math.sqrt(2 * math.pi * variance)
  return [{
    "theta": i / 10.0,
    "likelihood": density(i / 10.0, 10.0, likelihood_variance),
    "prior": density(i / 10.0, 5.0, 3.0),
    "posterior": density(i / 10.0, posterior_mean, posterior_variance),
  } for i in range(1, 151)]


def compare_reference(reference):
  summary = rows(reference / "normal_summary.csv")
  curves = rows(reference / "normal_curves.csv")
  if len(summary) != 1 or list(summary[0]) != list(SUMMARY_FIELDS):
    raise ValueError("R normal summary schema changed")
  expected_summary = (50, 10, 100, 5, 3, 2, 8, 1.2)
  for name, actual, expected in zip(SUMMARY_FIELDS, summary[0].values(), expected_summary, strict=True):
    near(actual, expected, f"R summary {name}", 1e-12)
  expected_curves = formulas()
  if len(curves) != 150 or list(curves[0]) != list(CURVE_FIELDS):
    raise ValueError("R normal curve schema or size changed")
  for index, (actual, expected) in enumerate(zip(curves, expected_curves, strict=True)):
    for field in CURVE_FIELDS:
      near(actual[field], expected[field], f"R curve {index + 1} {field}", 2e-12)
  return summary, curves


def compare_artifacts(directory, summary, curves):
  actual_summary, actual_curves = rows(directory / ARTIFACTS[0]), rows(directory / ARTIFACTS[1])
  if list(actual_summary[0]) != list(SUMMARY_FIELDS) or list(actual_curves[0]) != list(CURVE_FIELDS):
    raise ValueError("native CSV headers changed")
  for name, actual, expected in zip(SUMMARY_FIELDS, actual_summary[0].values(), summary[0].values(), strict=True):
    near(actual, expected, f"native summary {name}")
  for index, (actual, expected) in enumerate(zip(actual_curves, curves, strict=True)):
    for field in CURVE_FIELDS:
      near(actual[field], expected[field], f"native curve {index + 1} {field}")
  return actual_curves


def audit_svg(path, curves):
  root = ET.parse(path).getroot()
  attrs = root.attrib
  if (attrs.get("width"), attrs.get("height"), attrs.get("viewBox"), attrs.get("role")) != (
      "900", "660", "0 0 900 660", "img"):
    raise ValueError("Figure 13.1 canvas metadata changed")
  if attrs.get("data-candidate-rows") != "150" or attrs.get("data-coordinate-precision") != "float64":
    raise ValueError("Figure 13.1 candidate metadata changed")
  if float(attrs.get("data-jitter-y", "nan")) != 0:
    raise ValueError("Figure 13.1 has display jitter")
  if tuple(float(attrs[f"data-plot-{name}"]) for name in ("left", "top", "width", "height")) != (90, 75, 730, 400):
    raise ValueError("Figure 13.1 plot geometry changed")
  x = [float(row["theta"]) for row in curves]
  series = [field for field in CURVE_FIELDS[1:]]
  y = [float(row[field]) for row in curves for field in ("prior", *series)]
  xmin, xmax = min(x), max(x)
  ymin, ymax = min(y), max(y)
  xmin, xmax = xmin - 0.05 * (xmax - xmin), xmax + 0.05 * (xmax - xmin)
  ymin, ymax = ymin - 0.05 * (ymax - ymin), ymax + 0.05 * (ymax - ymin)
  for name, value in (("x-min", xmin), ("x-max", xmax), ("y-min", ymin), ("y-max", ymax)):
    near(attrs[f"data-{name}"], value, f"Figure range {name}", 1e-10)
  def pixel(xvalue, yvalue):
    return (90 + 730 * (xvalue - xmin) / (xmax - xmin),
            75 + 400 * (ymax - yvalue) / (ymax - ymin))
  lines = [element for element in root.iter() if element.attrib.get("class") == "line-series"]
  if [element.attrib.get("data-variable") for element in lines] != series:
    raise ValueError("Figure line series changed")
  number = r"[+-]?(?:\d+(?:\.\d*)?|\.\d+)(?:[eE][+-]?\d+)?"
  vertices = 0
  for line, name in zip(lines, series, strict=True):
    attrs = line.attrib
    if list(map(int, attrs["data-row-indices"].split(","))) != list(range(150)):
      raise ValueError(f"Figure {name} row order changed")
    xs, ys = ([float(value) for value in attrs[key].split(",")] for key in ("data-x-values", "data-y-values"))
    expected = [(x[i], float(curves[i][name])) for i in range(150)]
    if list(zip(xs, ys, strict=True)) != expected:
      raise ValueError(f"Figure {name} embedded data changed")
    points = re.findall(rf"([ML])\s*({number})\s+({number})", attrs["d"])
    if len(points) != 150 or not re.fullmatch(rf"(?:[ML]\s*{number}\s+{number}\s*)+", attrs["d"]):
      raise ValueError(f"Figure {name} path vertex count or syntax changed")
    for index, ((command, px, py), (xvalue, yvalue)) in enumerate(zip(points, expected, strict=True)):
      if command != ("M" if index == 0 else "L"):
        raise ValueError(f"Figure {name} path is disconnected")
      expected_px, expected_py = pixel(xvalue, yvalue)
      if abs(float(px) - expected_px) > 1e-8 or abs(float(py) - expected_py) > 1e-8:
        raise ValueError(f"Figure {name} pixel differs at vertex {index}")
      vertices += 1
  marks = [element for element in root.iter() if element.attrib.get("class") == "scatter-point"]
  if len(marks) != 1:
    raise ValueError("Figure density marker count changed")
  mark = marks[0].attrib
  if int(mark["data-row-index"]) != 0 or mark["data-x-variable"] != "theta" or mark["data-y-variable"] != "density":
    raise ValueError("Figure density marker metadata changed")
  expected_px, expected_py = pixel(0.1, float(curves[0]["prior"]))
  for key, expected in (("data-x", 0.1), ("data-y", float(curves[0]["prior"])), ("data-display-y", float(curves[0]["prior"])),
                        ("cx", expected_px), ("cy", expected_py)):
    tolerance = 1e-8 if key in ("cx", "cy") else 2e-12
    if abs(float(mark[key]) - expected) > tolerance:
      raise ValueError(f"Figure marker {key} differs")
  return vertices


def audit_json(path):
  events = [json.loads(line) for line in path.read_text().splitlines()]
  if not events or any(event.get("schema_version") != 1 for event in events):
    raise ValueError("native JSON envelope schema changed")
  artifacts = [event["data"] for event in events if event.get("result_type") == "PlotArtifactResult"
               and event.get("data", {}).get("path") == "figure_13_1.svg"]
  if len(artifacts) != 1:
    raise ValueError("missing Figure 13.1 plot artifact result")
  artifact = artifacts[0]
  if (artifact.get("format"), artifact.get("width"), artifact.get("height")) != ("svg", 900, 660):
    raise ValueError("plot artifact metadata changed")
  return len(events)


def audit_author(text, curves):
  blocks = dict((name, values) for name, *values in re.findall(
    r"^\s*(xeval|likelihood|prior|posterior)\s*\|\s*(\d+)\s+([^\s]+)\s+([^\s]+)\s+([^\s]+)\s+([^\s]+)",
    text, re.M))
  if set(blocks) != {"xeval", "likelihood", "prior", "posterior"}:
    raise ValueError("author summary table is incomplete")
  expected = {"xeval": [float(row["theta"]) for row in curves]}
  for name in ("likelihood", "prior", "posterior"):
    values = [float(row[name]) for row in curves]
    mean = math.fsum(values) / 150
    sd = math.sqrt(math.fsum((value - mean) ** 2 for value in values) / 149)
    expected[name] = [mean, sd, min(values), max(values)]
  differences = []
  for name, values in expected.items():
    printed_text = blocks[name][1:]
    printed = [float(value) for value in printed_text]
    actual = [7.55, 4.344537, 0.1, 15] if name == "xeval" else values
    for field, value, shown_text, shown in zip(("mean", "sd", "min", "max"), actual, printed_text, printed, strict=True):
      unit = 10.0 ** Decimal(shown_text).as_tuple().exponent
      if abs(value - shown) > 0.5 * unit + 1e-12:
        raise ValueError(f"author {name} {field} does not round to independent value")
      if value != shown:
        differences.append((name, field, value - shown))
  return differences


def audit_controls(binary, root):
  invalid = root / "invalid_prior"
  invalid.mkdir()
  source = invalid / "normal_prior.csv"
  source.write_text("sample_size,sample_mean,observation_variance,prior_mean,prior_variance\n50,10,100,5,0\n")
  before = source.read_bytes()
  result = subprocess.run([str(binary), "--json", "-f", str(HERE / "normal.td")], cwd=invalid,
                          capture_output=True, text=True)
  if result.returncode == 0 or not any(text in result.stdout + result.stderr for text in ("sql failed", "positive")) or source.read_bytes() != before:
    raise ValueError("invalid prior variance did not fail without changing input")
  if any((invalid / name).exists() for name in ARTIFACTS):
    raise ValueError("invalid prior variance created output artifacts")

  occupied = root / "occupied_summary"
  occupied.mkdir()
  source = occupied / "normal_prior.csv"
  source.write_bytes((HERE / "normal_prior.csv").read_bytes())
  summary = occupied / "normal_summary.csv"
  summary.write_text("preserve this summary\n")
  before = source.read_bytes()
  result = subprocess.run([str(binary), "--json", "-f", str(HERE / "normal.td")], cwd=occupied,
                          capture_output=True, text=True)
  if result.returncode == 0 or "already exists" not in (result.stdout + result.stderr) or source.read_bytes() != before:
    raise ValueError("occupied summary did not preserve input/output")
  if summary.read_text() != "preserve this summary\n" or any((occupied / name).exists() for name in ARTIFACTS[1:]):
    raise ValueError("occupied summary changed output artifacts")


def main():
  parser = argparse.ArgumentParser(description=__doc__)
  parser.add_argument("binary", type=Path)
  parser.add_argument("author_directory", type=Path)
  parser.add_argument("fresh_output_directory", type=Path)
  args = parser.parse_args()
  binary, author, output = args.binary.resolve(), args.author_directory.resolve(), args.fresh_output_directory.resolve()
  if output.exists():
    raise ValueError(f"fresh output directory already exists: {output}")
  output.mkdir()
  source = output / "normal_prior.csv"
  shutil.copyfile(HERE / "normal_prior.csv", source)
  text = source_values(author, source)
  json_log = run_native(binary, output, "--json")
  text_dir = output / "text"
  text_dir.mkdir()
  shutil.copyfile(source, text_dir / source.name)
  run_native(binary, text_dir, "--text")
  for name in ARTIFACTS:
    if (output / name).read_bytes() != (text_dir / name).read_bytes():
      raise ValueError(f"{name} differs between JSON and text modes")
  reference = output / "reference"
  subprocess.run(["Rscript", str(HERE / "reference.R"), str(source), str(reference)], check=True)
  summary, curves = compare_reference(reference)
  native_curves = compare_artifacts(output, summary, curves)
  vertices = audit_svg(output / "figure_13_1.svg", native_curves)
  events = audit_json(json_log)
  differences = audit_author(text, curves)
  audit_controls(binary, output)
  print(f"PASS: R-strict summary, 150 independent density rows, {vertices} SVG line vertices, "
        f"{events} JSON envelopes, and byte-identical JSON/text artifacts")
  print(f"Author scalar/list and displayed summaries pass rounding; {len(differences)} displayed values differ from strict R values only by rounding")


if __name__ == "__main__":
  main()
