#!/usr/bin/env python3
"""Audit the author-data competing-risks Cox fits and Figure 19.2."""

import argparse
import csv
from decimal import Decimal
import hashlib
import json
import math
from pathlib import Path
import re
import subprocess
import xml.etree.ElementTree as ET


HERE = Path(__file__).resolve().parent
DURATION = HERE.parent / "mma17p4duration"
SOURCES = {
  "ema1996.dta": "98ba2e5e033b4d2423a5fe1c8c0218e3aaf1898c63c4ab5a89910edda5427a29",
  "mma19p1comprisks.do": "48cf418ef02fb1ee920c672fa81157f4e1e9bf7c3ffc4f0a071914a165a01167",
  "mma19p1comprisks.txt": "a6cfe35125adab448d90c4a3ec623a3544e618ac62cf303a924f35669770362a",
}
ALIASES = dict(RR="reprate", DR="disrate", UI="ui", RRUI="rr_ui", DRUI="dr_ui", LOGWAGE="logwage")
CASES = [("full_time", 1073), ("part_time", 339), ("unknown_job", 574)]
COEFFICIENT_FIELDS = ["value", "standard_error", "statistic", "p_value", "confidence_lower", "confidence_upper"]
PREDICTIONS = "competing_cox_predictions.csv"
BASELINES = "competing_cox_baselines.csv"
FIGURE = "figure_19_2.svg"
SURVIVORS = "competing_cox_survivors.csv"
SURVIVOR_FIGURE = "figure_19_1.svg"
SURVIVOR_PATHS = ["full_survival", "part_survival", "unknown_survival"]


def rows(path):
  with path.open(newline="") as file:
    return list(csv.DictReader(file))


def near(actual, expected, label, relative=False):
  actual, expected = float(actual), float(expected)
  tolerance = (1e-300 if relative else 1e-9) + 1e-8 * abs(expected)
  if not math.isfinite(actual) or not math.isfinite(expected) or abs(actual - expected) > tolerance:
    raise ValueError(f"{label}: {actual} vs {expected}")


def rounded(actual, printed):
  unit = 10.0 ** Decimal(printed).as_tuple().exponent
  if abs(actual - float(printed)) > 0.500000001 * unit:
    raise ValueError(f"author log: {actual} does not round to {printed}")


def run_native(binary, folder, mode):
  path = folder / ("native.jsonl" if mode == "--json" else "native.txt")
  with path.open("w") as file:
    subprocess.run([binary, mode, "-f", HERE / "cox.td"], cwd=folder, stdout=file, check=True)
  return path.read_text()


def audit_author(fits, program, log):
  stripped = re.sub(r"/\*.*?\*/", " ", program, flags=re.S)
  xlist = re.search(r"global xlist\s+(.*?)\n\s*\*\*\* \(1A\)", stripped, re.S)[1].split()
  design = [ALIASES.get(name, name) for name in xlist]
  blocks = log.split("Cox regression -- Breslow method for ties")[1:]
  fields = 0
  coefficients = []
  for i, (fit, block) in enumerate(zip(fits, blocks, strict=True), 1):
    if fit["predictors"] != design or len(design) != 40:
      raise ValueError(f"censor{i}: predictor design differs from the author program")
    block = block.split(f". estimates store bcoxrisk{i}", 1)[0]
    terms = {row["name"]: row for row in fit["coefficients"]}
    coefficients.append(terms)
    seen = set()
    for line in block.splitlines():
      name, pipe, values = line.partition("|")
      name = ALIASES.get(name.strip(), name.strip())
      if not pipe or name not in terms:
        continue
      if name in seen:
        raise ValueError(f"censor{i}: duplicate author coefficient {name}")
      seen.add(name)
      for field, printed in zip(COEFFICIENT_FIELDS, values.split(), strict=True):
        rounded(terms[name][field], printed)
        fields += 1
    if seen != set(terms):
      raise ValueError(f"censor{i}: incomplete author coefficient table")
    for pattern, value in [
      (r"Number of obs", fit["observation_count"]), (r"No\. of failures", fit["failure_count"]),
      (r"Time at risk", 20887), (r"Wald chi2\(40\)", fit["omnibus_wald"]["statistic"]),
      (r"Log pseudo-likelihood", fit["log_likelihood"]), (r"Prob > chi2", fit["omnibus_wald"]["p_value"]),
    ]:
      rounded(value, re.search(pattern + r"\s*=\s*([-\d.]+)", block)[1])
      fields += 1

  compact = log.split(". estimates table bcoxrisk1 bcoxrisk2 bcoxrisk3,", 1)[1].split("legend: b/se", 1)[0]
  previous = None
  used = set()
  for line in compact.splitlines():
    name, pipe, values = line.partition("|")
    printed = values.split()
    name = ALIASES.get(name.strip(), name.strip())
    if not pipe or len(printed) != 3:
      continue
    if name in {*ALIASES.values(), "tenure"}:
      actual = [fit[name]["value"] for fit in coefficients]
      previous = name
      used.add(("estimate", name))
    elif not name and previous:
      actual = [fit[previous]["standard_error"] for fit in coefficients]
      used.add(("se", previous))
      previous = None
    elif name in ("N", "ll"):
      actual = [fit["observation_count" if name == "N" else "log_likelihood"] for fit in fits]
      used.add((name, ""))
    else:
      continue
    for value, text in zip(actual, printed, strict=True):
      rounded(value, text)
      fields += 1
  if len(used) != 16 or fields != 786:
    raise ValueError(f"incomplete author report audit: {len(used)} compact rows, {fields} fields")
  return fields


def audit_r(fits, work, original):
  source = rows(work / "duration.csv")
  predicted = rows(work / PREDICTIONS)
  curves = rows(work / BASELINES)
  times = list(range(29))
  expected_fields = ["source_row", "spell", "censor1", "censor2", "censor3", "censor4"]
  if (len(source) != 3343 or len(predicted) != len(source)
      or [int(row["source_row"]) for row in predicted] != list(range(1, 3344))
      or list(predicted[0]) != expected_fields + [f"{cause}_{suffix}" for cause, _ in CASES for suffix in ("xb", "h")]
      or list(curves[0]) != ["spell", *(cause for cause, _ in CASES)]
      or [float(row["spell"]) for row in curves] != times):
    raise ValueError("unexpected source cohort, prediction keys or baseline grid")
  for row, prediction in zip(source, predicted, strict=True):
    if any(float(row[name]) != float(prediction[name]) for name in expected_fields):
      raise ValueError(f"prediction changed a source value at row {row['source_row']}")

  gate_count = 0
  for index, ((cause, failures), fit) in enumerate(zip(CASES, fits, strict=True), 1):
    event = f"censor{index}"
    ref = work / event
    subprocess.run(["Rscript", DURATION / "cox_reference.R", work / "duration.csv", ref, original, event], check=True)
    terms = (ref / "parameter_names.txt").read_text().splitlines()
    if (fit["time_variable"] != "spell" or fit["failure_variable"] != event or fit["failure_count"] != failures
        or fit["include_intercept"] or not fit["robust"] or not fit["converged"] or fit["ties"] != "breslow"
        or fit["covariance"] != "full_efficient_martingale_score_sandwich"
        or fit["sample"]["retained_indices"] != list(range(len(source)))
        or list(row["name"] for row in fit["coefficients"]) != terms
        or fit["covariance_parameter_names"] != terms):
      raise ValueError(f"{cause}: fit sample or method changed")
    gates = rows(ref / "robust.csv")
    for gate in gates:
      value = fit
      for part in gate["path"].strip("/").split("/"):
        value = value[int(part)] if isinstance(value, list) else value[part]
      near(value, gate["value"], (cause, gate["path"]), gate["path"].endswith("p_value"))
    gate_count += len(gates)
    for expected, actual in zip(rows(ref / "predictions.csv"), predicted, strict=True):
      if int(expected["source_row"]) != int(actual["source_row"]):
        raise ValueError(f"{cause}: reference prediction order changed")
      near(actual[f"{cause}_xb"], expected["xb"], cause)
      near(actual[f"{cause}_h"], expected["cumulative_hazard"], cause)
    for expected, actual in zip(rows(ref / "baseline_zero.csv"), curves, strict=True):
      if float(actual["spell"]) != float(expected["spell"]):
        raise ValueError(f"{cause}: reference baseline keys changed")
      near(actual[cause], expected["cumulative_hazard"], cause, relative=True)
  for source_row, original_row in zip(source, rows(work / "censor1" / "source_hex.csv"), strict=True):
    if source_row.keys() != original_row.keys() or any(float(x) != float.fromhex(original_row[name])
                                                       for name, x in source_row.items()):
      raise ValueError(f"incorrect DTA conversion at source row {source_row['source_row']}")
  return gate_count, curves


def audit_kp(fits, work, original):
  ref = work / "kp_reference.csv"
  subprocess.run(["Rscript", HERE / "kp_reference.R", original, ref], check=True)
  curves = rows(work / SURVIVORS)
  reference = rows(ref)
  labels = [cause for cause, _ in CASES]
  if (list(curves[0]) != ["spell", *labels] or list(reference[0]) != ["spell", *labels]
      or [float(row["spell"]) for row in curves] != list(range(29))):
    raise ValueError("unexpected product-limit output grid")
  for actual, expected in zip(curves, reference, strict=True):
    if float(actual["spell"]) != float(expected["spell"]):
      raise ValueError("reference product-limit grid differs")
    for name in labels:
      near(actual[name], expected[name], (name, actual["spell"]), relative=True)
  for fit, label in zip(fits, labels, strict=True):
    center_index = math.fsum(coefficient["value"] * value for coefficient, value in
                             zip(fit["coefficients"], fit["baseline_reference_values"], strict=True))
    for step, failure in zip(fit["kp_baseline"], fit["baseline"], strict=True):
      if step["time"] != failure["time"]:
        raise ValueError(f"{label}: product-limit and Breslow failure times differ")
      survival_zero = float(reference[int(step["time"])][label])
      near(step["survival"], survival_zero ** math.exp(center_index), label, relative=True)
      near(step["log_negative_log_survival"], math.log(-math.log(survival_zero)) + center_index, label)
  return curves


def audit_svg(path, curves, series_names, origin):
  svg = ET.parse(path).getroot()
  ns = "{http://www.w3.org/2000/svg}"
  series = {p.get("data-variable"): p for p in svg.iter(ns + "path") if p.get("class") == "line-series"}
  if set(series) != set(series_names):
    raise ValueError(f"{path}: expected one path for each cause")
  left, top, width, height = (float(svg.attrib[f"data-plot-{name}"]) for name in ("left", "top", "width", "height"))
  xmin, xmax, ymin, ymax = (float(svg.attrib[f"data-{name}"]) for name in ("x-min", "x-max", "y-min", "y-max"))
  count = 0
  for (cause, _), name in zip(CASES, series_names, strict=True):
    series_path = series[name]
    expected = [(0.0, origin)]
    for previous, current in zip(curves, curves[1:]):
      expected.extend([(float(current["spell"]), float(previous[cause])),
                       (float(current["spell"]), float(current[cause]))])
    xs, ys = ([float(x) for x in series_path.attrib[f"data-{axis}-values"].split(",")] for axis in ("x", "y"))
    if list(zip(xs, ys, strict=True)) != expected:
      raise ValueError(f"{path} {cause}: embedded data differ from the audited step values")
    coordinate = r"([ML])\s*([-\d.eE+]+)\s+([-\d.eE+]+)"
    if re.fullmatch(rf"(?:{coordinate}\s*)+", series_path.attrib["d"]) is None:
      raise ValueError(f"{path} {cause}: unexpected SVG path commands")
    geometry = re.findall(coordinate, series_path.attrib["d"])
    for index, ((verb, px, py), (x, y)) in enumerate(zip(geometry, expected, strict=True)):
      if verb != ("M" if index == 0 else "L"):
        raise ValueError(f"{path} {cause}: a step path is disconnected at position {index}")
      near(px, left + width * (x - xmin) / (xmax - xmin), cause)
      near(py, top + height * (1 - (y - ymin) / (ymax - ymin)), cause)
      count += 1
  return count


def main():
  parser = argparse.ArgumentParser(description=__doc__)
  parser.add_argument("binary", type=Path)
  parser.add_argument("author_directory", type=Path)
  parser.add_argument("fresh_output_directory", type=Path)
  args = parser.parse_args()
  author = args.author_directory.resolve()
  for name, expected in SOURCES.items():
    if hashlib.sha256((author / name).read_bytes()).hexdigest() != expected:
      raise ValueError(f"{name}: author SHA-256 mismatch")
  out = args.fresh_output_directory.resolve()
  out.mkdir()
  subprocess.run(["Rscript", DURATION / "prepare.R", author / "ema1996.dta", out / "duration.csv"], check=True)
  output = run_native(args.binary.resolve(), out, "--json")
  events = list(map(json.loads, output.splitlines()))
  fits = [entry["data"] for entry in events if entry["result_type"] == "CoxResult"]
  summary, = [entry["data"]["rows"][0] for entry in events if entry["result_type"] == "TableResult"]
  if summary != [3343, 1073, 339, 574, 1255, 102, 20887]:
    raise ValueError(f"unexpected author cohort: {summary}")
  printed = audit_author(fits, (author / "mma19p1comprisks.do").read_text(), (author / "mma19p1comprisks.txt").read_text())
  gates, curves = audit_r(fits, out, author / "ema1996.dta")
  surviving = audit_kp(fits, out, author / "ema1996.dta")
  vertices = audit_svg(out / FIGURE, curves, [cause for cause, _ in CASES], 0.0)
  survivor_vertices = audit_svg(out / SURVIVOR_FIGURE, surviving, SURVIVOR_PATHS, 1.0)
  text = out / "text"
  text.mkdir()
  (text / "duration.csv").write_bytes((out / "duration.csv").read_bytes())
  if run_native(args.binary.resolve(), text, "--text").count("Cox proportional hazards") != 3:
    raise ValueError("expected three terminal Cox reports")
  for name in (PREDICTIONS, BASELINES, FIGURE, SURVIVORS, SURVIVOR_FIGURE):
    if (out / name).read_bytes() != (text / name).read_bytes():
      raise ValueError(f"output modes produce different {name}")
  print(f"Three Cox fits, {gates} R fields, {3343 * 6} predictions, 87 baseline values, {printed} author facts and {vertices} SVG vertices pass")
  print(f"Three Kalbfleisch–Prentice baselines, 87 R points and {survivor_vertices} SVG vertices pass")


if __name__ == "__main__":
  main()
