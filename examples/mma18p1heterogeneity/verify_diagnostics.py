#!/usr/bin/env python3
"""Reconcile Chapter 18 Cox–Snell residuals, Kaplan–Meier tables and SVG paths."""

import argparse
import csv
import hashlib
import json
from pathlib import Path
import re
import subprocess
import sys
import xml.etree.ElementTree as ET


HERE = Path(__file__).resolve().parent
DURATION = HERE.parent / "mma17p4duration"
sys.path.insert(0, str(HERE.parent / "mma19p1comprisks"))
from verify_cox import ALIASES, near, rounded, rows


SOURCES = {
  "ema1996.dta": "98ba2e5e033b4d2423a5fe1c8c0218e3aaf1898c63c4ab5a89910edda5427a29",
  "mma18p1heterogeneity.do": "82a51de7f19edb45f8f6d8c97f7e7b993eeac352b9372b6948343af69257767a",
  "mma18p1heterogeneity.txt": "4f0d6d79ed91065e61313ee2e5dd262f7df0d6af7d82689e0b24eb6cd54a9d7b",
}
MODELS = [
  ("exponential", 2, "reference.R", "cumulative_hazard"),
  ("weibull", 4, "weibull_reference.R", "cumulative_hazard"),
  ("weibull_ig", 5, "weibull_frailty_reference.R", "marginal_cumulative_hazard"),
]
RESIDUALS = "cox_snell_residuals.csv"
CURVES = "cox_snell_curves.csv"
ARTIFACTS = [RESIDUALS, CURVES, *(f"figure_18_{number}.svg" for _, number, _, _ in MODELS)]


def run(binary, root, mode, script=HERE / "diagnostics.td"):
  report = root / ("native.jsonl" if mode == "--json" else "native.txt")
  with report.open("w") as stream:
    subprocess.run([binary, mode, "-f", script], cwd=root, stdout=stream, check=True)
  if mode == "--json":
    return list(map(json.loads, report.read_text().splitlines()))


def audit_fits(entries):
  fits = [entry["data"] for entry in entries if entry["result_type"] in ("PoissonResult", "WeibullResult")]
  exponential, weibull, frailty = fits
  if (exponential["outcome"] != "censor1" or exponential["count_sum"] != 1073
      or exponential["offset_variable"] != "log_spell"
      or exponential["covariance"] != "robust_sandwich_n_over_n_minus_1"
      or weibull.get("inverse_gaussian_frailty") is not None
      or frailty["frailty"] != "inverse_gaussian_unshared_mean_one"):
    raise ValueError("incorrect Cox–Snell fit specifications")
  for fit in (weibull, frailty):
    if fit["failure_variable"] != "censor1" or fit["failure_count"] != 1073 or not fit["robust"]:
      raise ValueError("incorrect Weibull event definition")
  for fit in fits:
    if (fit["observation_count"] != 3343 or not fit["include_intercept"]
        or len(fit["predictors"]) != 40 or fit["sample"]["retained_indices"] != list(range(3343))):
      raise ValueError("incorrect original fit cohort or design")
  return fits


def audit_author(fits, residuals, log):
  exponential, weibull, frailty = fits
  count = 0
  for command, columns in [
    ("bexp bexpgamma", [exponential]),
    ("bweibIG bweib", [frailty, weibull]),
  ]:
    block = log.split(f". estimates table {command},", 1)[1].split("legend: b/t", 1)[0]
    coefficients = [{row["name"]: row for row in fit["coefficients"]} for fit in columns]
    previous = None
    for line in block.splitlines():
      label, pipe, printed = line.partition("|")
      name = ALIASES.get(label.strip(), label.strip())
      name = "intercept" if name == "_cons" else name
      if not pipe or len(printed.split()) != 2:
        continue
      if name in {*ALIASES.values(), "intercept"}:
        previous = name
        expected = [terms[name]["value"] for terms in coefficients]
      elif not name and previous:
        expected = [terms[previous]["statistic"] for terms in coefficients]
        previous = None
      elif name == "N":
        expected = [fit["observation_count"] for fit in columns]
      elif name == "ll":
        expected = [fit.get("normalized_log_likelihood", fit["log_likelihood"]) for fit in columns]
      else:
        continue
      for value, displayed in zip(expected, printed.split()[:len(columns)], strict=True):
        rounded(value, displayed)
        count += 1
  if count != 48:
    raise ValueError(f"incomplete author table fields: found {count}")
  for model, number, _, _ in MODELS:
    block = log.split(f". * Figure 18.{number}", 1)[1].split(". sts generate", 1)[0]
    greatest_exit = re.search(r"last observed exit t\s*=\s*([\d.]+)", block)[1]
    rounded(max(float(row[model]) for row in residuals), greatest_exit)
  return count + len(MODELS)


def model_reference(root, original):
  source = rows(root / "duration.csv")
  native = rows(root / RESIDUALS)
  keys = ["source_row", "spell", "censor1"]
  if [int(row["source_row"]) for row in native] != list(range(1, 3344)):
    raise ValueError("source order lost in residual export")
  independent = [{key: row[key] for key in keys} for row in source]
  for model, _, script, field in MODELS:
    reference = root / f"{model}_reference"
    subprocess.run(["Rscript", DURATION / script, root / "duration.csv", reference, original], check=True)
    if model == "exponential":
      for actual, expected in zip(source, rows(reference / "source_hex.csv"), strict=True):
        if actual.keys() != expected.keys() or any(float(value) != float.fromhex(expected[key]) for key, value in actual.items()):
          raise ValueError(f"lossy original DTA input at row {actual['source_row']}")
    for actual, expected, combined in zip(native, rows(reference / "predictions.csv"), independent, strict=True):
      if any(float(actual[key]) != float(combined[key]) for key in keys) or actual["source_row"] != expected["source_row"]:
        raise ValueError(f"{model}: residual/source key mismatch")
      near(actual[model], expected[field], (model, combined["source_row"]), True)
      combined[model] = expected[field]
  output = root / "independent_residuals.csv"
  with output.open("w", newline="") as stream:
    writer = csv.DictWriter(stream, fieldnames=list(independent[0]))
    writer.writeheader()
    writer.writerows(independent)
  return len(native) * len(MODELS), output


def audit_curves(root, residual_path, curve_file=CURVES, models=()):
  reference = root / "independent_curves.csv"
  subprocess.run(["Rscript", HERE / "km_reference.R", residual_path, reference, *models], check=True)
  actual = rows(root / curve_file)
  for native, independent in zip(actual, rows(reference), strict=True):
    key = native["model_name"], native["residual"]
    for field in ("model_name", "at_risk", "failures", "censored"):
      if native[field] != independent[field]:
        raise ValueError(f"{key}: {field} differs from R Kaplan–Meier")
    near(native["residual"], independent["residual"], key, True)
    near(native["survivor"], independent["survivor"], key, True)
    if bool(native["cumulative_hazard"]) != bool(independent["cumulative_hazard"]):
      raise ValueError(f"{key}: inconsistent terminal zero-survivor representation")
    if native["cumulative_hazard"]:
      near(native["cumulative_hazard"], independent["cumulative_hazard"], key)
  return actual


def audit_svg(path, curve):
  empirical, reference = [(0.0, 0.0)], [(0.0, 0.0)]
  previous = 0.0
  for index, row in enumerate(curve):
    if int(row["failures"]) == 0 and index != len(curve) - 1:
      continue
    x = float(row["residual"])
    empirical.append((x, previous))
    reference.append((x, x))
    if int(row["failures"]) > 0:
      reference.append((x, x))
      if row["cumulative_hazard"]:
        previous = float(row["cumulative_hazard"])
        empirical.append((x, previous))
  tree = ET.parse(path).getroot()
  namespace = "{http://www.w3.org/2000/svg}"
  series = {line.get("data-variable"): line for line in tree.iter(namespace + "path")
            if line.get("class") == "line-series"}
  expected = {"empirical": empirical, "reference_line": reference}
  if set(series) != set(expected):
    raise ValueError(f"{path}: expected a KM step path and unit-slope reference")
  left, top, width, height = (float(tree.attrib[f"data-plot-{name}"]) for name in ("left", "top", "width", "height"))
  xmin, xmax, ymin, ymax = (float(tree.attrib[f"data-{name}"]) for name in ("x-min", "x-max", "y-min", "y-max"))
  coordinate = r"([ML])\s*([-\d.eE+]+)\s+([-\d.eE+]+)"
  for name, vertices in expected.items():
    line = series[name]
    xs, ys = ([float(v) for v in line.attrib[f"data-{axis}-values"].split(",")] for axis in ("x", "y"))
    if list(zip(xs, ys, strict=True)) != vertices:
      raise ValueError(f"{path}: {name} embedded SVG vertices differ")
    if re.fullmatch(rf"(?:{coordinate}\s*)+", line.attrib["d"]) is None:
      raise ValueError(f"{path}: unexpected SVG path commands")
    geometry = re.findall(coordinate, line.attrib["d"])
    for i, ((command, px, py), (x, y)) in enumerate(zip(geometry, vertices, strict=True)):
      if command != ("M" if i == 0 else "L"):
        raise ValueError(f"{path}: {name} SVG path is disconnected")
      near(px, left + width * (x - xmin) / (xmax - xmin), (path, name, i))
      near(py, top + height * (1 - (y - ymin) / (ymax - ymin)), (path, name, i))
  return len(empirical) + len(reference)


def audit_plots(root, curves):
  return sum(audit_svg(root / f"figure_18_{number}.svg", [row for row in curves if row["model_name"] == model])
             for model, number, _, _ in MODELS)


def audit_controls(binary, root):
  fixture = (
    "source_row,spell,censor1,exponential,weibull,weibull_ig\n"
    "4,1,1,3,2,3\n2,1,0,1,1,3\n1,1,1,1,1,1\n3,1,0,2,3,2\n"
  )
  helper = HERE / "residual_curves.td"
  for case in ("ties", "invalid", "occupied"):
    folder = root / case
    folder.mkdir()
    input_path = folder / "residual_input.csv"
    input_path.write_text(fixture if case != "invalid" else fixture.replace("4,1,1,3", "4,1,1,0"))
    script = folder / "control.td"
    script.write_text(f'use residual_input.csv\nrun "{helper}"\n')
    if case == "ties":
      run(binary, folder, "--json", script)
      if [row["source_row"] for row in rows(folder / RESIDUALS)] != ["1", "2", "3", "4"]:
        raise ValueError("residual output did not restore source order")
      audit_plots(folder, audit_curves(folder, input_path))
      continue
    occupied = folder / RESIDUALS
    if case == "occupied":
      occupied.write_text("preserve the existing artifact\n")
    before = input_path.read_bytes()
    result = subprocess.run([binary, "--json", "-f", script], cwd=folder, capture_output=True)
    last = json.loads(result.stdout.splitlines()[-1])
    expected = "sql failed" if case == "invalid" else "already exists"
    if not result.returncode or expected not in last["error"]["message"] or input_path.read_bytes() != before:
      raise ValueError(f"{case}: failed script did not preserve its input")
    artifacts = [name for name in ARTIFACTS if (folder / name).exists()]
    if (case == "invalid" and artifacts) or (case == "occupied" and (
      artifacts != [RESIDUALS] or occupied.read_text() != "preserve the existing artifact\n"
    )):
      raise ValueError(f"{case}: failed script changed its outputs")


def main():
  parser = argparse.ArgumentParser(description=__doc__)
  parser.add_argument("binary", type=Path)
  parser.add_argument("author_directory", type=Path)
  parser.add_argument("fresh_output_directory", type=Path)
  args = parser.parse_args()
  author, out, binary = args.author_directory.resolve(), args.fresh_output_directory.resolve(), args.binary.resolve()
  for name, expected in SOURCES.items():
    if hashlib.sha256((author / name).read_bytes()).hexdigest() != expected:
      raise ValueError(f"{name}: author SHA-256 mismatch")
  out.mkdir()
  original = author / "ema1996.dta"
  subprocess.run(["Rscript", DURATION / "prepare.R", original, out / "duration.csv"], check=True)
  fits = audit_fits(run(binary, out, "--json"))
  printed = audit_author(fits, rows(out / RESIDUALS), (author / "mma18p1heterogeneity.txt").read_text())
  n_residuals, independent = model_reference(out, original)
  curves = audit_curves(out, independent)
  vertices = audit_plots(out, curves)
  text = out / "text"
  text.mkdir()
  (text / "duration.csv").write_bytes((out / "duration.csv").read_bytes())
  run(binary, text, "--text")
  if any((text / artifact).read_bytes() != (out / artifact).read_bytes() for artifact in ARTIFACTS):
    raise ValueError("text and JSON CSV or SVG bytes differ")
  audit_controls(binary, out)
  print(f"{n_residuals} R residuals, {len(curves)} KM risk rows, {vertices} SVG vertices, "
        f"{printed} printed author fields and three control scenarios pass")


if __name__ == "__main__":
  main()
