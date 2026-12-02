#!/usr/bin/env python3
"""Check the Figure 18.3 residual workflow against a direct duration likelihood."""

import argparse
import csv
from decimal import Decimal
import hashlib
import json
import math
from pathlib import Path
import re
import subprocess

from verify_diagnostics import ALIASES, DURATION, HERE, SOURCES, audit_curves, audit_svg, near, rounded, rows, run


MODEL = "exponential_gamma"
SCRIPT = HERE / f"{MODEL}.td"
RESIDUALS = "cox_snell_exponential_gamma_residuals.csv"
CURVES = "cox_snell_exponential_gamma_curves.csv"
FIGURE = "figure_18_3.svg"
ARTIFACTS = (RESIDUALS, CURVES, FIGURE)
COEFFICIENT_FIELDS = ("value", "standard_error", "statistic", "p_value", "confidence_lower", "confidence_upper")


def native_fit(entries):
  fit, = [entry["data"] for entry in entries if entry["result_type"] == "NbregResult"]
  cohort, fit_predictions = [entry["data"] for entry in entries if entry["result_type"] == "TableResult"]
  data = dict(zip(cohort["headers"], cohort["rows"][0], strict=True))
  if (fit["outcome"] != "censor1" or fit["count_sum"] != 1073 or fit["zero_count"] != 2270
      or not fit["include_intercept"] or not fit["converged"]
      or fit["offset_variable"] != "log_spell" or fit["offset_coefficient"] != 1
      or fit["parameter_count"] != 42 or fit["observation_count"] != 3343
      or fit["covariance"] != "robust_sandwich_n_over_n_minus_1"
      or fit["likelihood_ratio_p_value"] is not None
      or fit["sample"]["retained_indices"] != list(range(3343))
      or fit_predictions["rows"] != [[3343]]
      or data["intervals_at_risk"] != 20887 or data["full_time_events"] != 1073):
    raise ValueError("incorrect original exponential-gamma fit sample or specification")
  fit["duration_density_log_likelihood"] = fit["log_likelihood"] - data["likelihood_offset"]
  fit["null_duration_density_log_likelihood"] = fit["null_log_likelihood"] - data["likelihood_offset"]
  fit["covariance_correction"] = fit["observation_count"] / (fit["observation_count"] - 1)
  return fit


def audit_author(fit, native, log):
  block = log.split("Exponential regression -- log relative-hazard form")[2].split(". estimates store bexpgamma")[0]
  if "Gamma frailty" not in block:
    raise ValueError("expected the author gamma frailty fit")
  terms = {row["name"]: row for row in fit["coefficients"]}
  dispersion = fit["dispersion"]
  z = dispersion["log_alpha"] / dispersion["log_alpha_standard_error"]
  ancillary = {
    "/ln_the": [dispersion["log_alpha"], dispersion["log_alpha_standard_error"], z,
      math.erfc(abs(z) / math.sqrt(2)), dispersion["log_alpha_confidence_lower"],
      dispersion["log_alpha_confidence_upper"]],
    "theta": [dispersion[field] for field in (
      "alpha", "alpha_standard_error", "alpha_confidence_lower", "alpha_confidence_upper")],
  }
  count = 0
  differences = []
  seen = set()
  for line in block.splitlines():
    label, pipe, printed = line.partition("|")
    name = ALIASES.get(label.strip(), label.strip())
    name = "intercept" if name == "_cons" else name
    if not pipe:
      continue
    if name in terms:
      expected = [terms[name][field] for field in COEFFICIENT_FIELDS]
    elif name in ancillary:
      expected = ancillary[name]
    else:
      continue
    seen.add(name)
    for value, displayed in zip(expected, printed.split(), strict=True):
      error = abs(value - float(displayed))
      if error > 0.500000001 * 10.0 ** Decimal(displayed).as_tuple().exponent:
        differences.append((name, error))
      count += 1
  if seen != set(terms) | set(ancillary) or count != 256:
    raise ValueError("incomplete detailed author results")
  for pattern, value in [
    (r"No\. of subjects", fit["observation_count"]),
    (r"Number of obs", fit["observation_count"]),
    (r"No\. of failures", fit["count_sum"]),
    (r"Time at risk", 20887),
    (r"Log pseudo-likelihood", fit["log_likelihood"]),
    (r"Wald chi2\(40\)", fit["omnibus_wald"]["statistic"]),
    (r"Prob > chi2", fit["omnibus_wald"]["p_value"]),
  ]:
    rounded(value, re.search(pattern + r"\s*=\s*([-\d.]+)", block)[1])
    count += 1

  compact = log.split(". estimates table bexp bexpgamma,", 1)[1].split("legend: b/t", 1)[0]
  previous = None
  compact_count = 0
  for line in compact.splitlines():
    label, pipe, printed = line.partition("|")
    name = ALIASES.get(label.strip(), label.strip())
    name = "intercept" if name == "_cons" else name
    if not pipe or len(printed.split()) != 2:
      continue
    if name in {*ALIASES.values(), "intercept"}:
      previous = name
      expected = terms[name]["value"]
    elif not name and previous:
      expected = terms[previous]["statistic"]
      previous = None
    elif name in ("N", "ll"):
      expected = fit["observation_count" if name == "N" else "log_likelihood"]
    else:
      continue
    rounded(expected, printed.split()[1])
    compact_count += 1
  if compact_count != 16:
    raise ValueError("incomplete compact author results")
  figure = log.split(". * Figure 18.3", 1)[1].split(". sts generate", 1)[0]
  maximum = re.search(r"last observed exit t\s*=\s*([\d.]+)", figure)[1]
  rounded(max(float(row[MODEL]) for row in native), maximum)
  return count + compact_count + 1, differences


def audit_reference(root, original, fit, native):
  reference = root / "gamma_reference"
  subprocess.run(["Rscript", HERE / "exponential_gamma_reference.R",
    root / "duration.csv", reference, original], check=True)
  predictors = (reference / "parameter_names.txt").read_text().splitlines()
  if (fit["covariance_parameter_names"] != predictors or fit["predictors"] != predictors[1:-1]
      or [term["name"] for term in fit["coefficients"]] != predictors[:-1]):
    raise ValueError("fit parameters differ from the reference design")
  gates = rows(reference / "robust.csv")
  paths = {row["path"] for row in gates}
  if len(paths) != len(gates) or sum(path.startswith("/covariance_matrix/") for path in paths) != 42 * 42:
    raise ValueError("missing or repeated independent fit fields")
  for gate in gates:
    value = fit
    for part in gate["path"].strip("/").split("/"):
      value = value[int(part)] if isinstance(value, list) else value[part]
    near(value, gate["value"], gate["path"], gate["path"].endswith("p_value"))

  if [int(row["source_row"]) for row in native] != list(range(1, 3344)):
    raise ValueError("source order lost in gamma residual export")
  independent = []
  source = rows(root / "duration.csv")
  for raw, exact, actual, modeled in zip(source, rows(reference / "source_hex.csv"),
      native, rows(reference / "predictions.csv"), strict=True):
    if raw.keys() != exact.keys() or any(float(value) != float.fromhex(exact[key]) for key, value in raw.items()):
      raise ValueError(f"lossy original DTA input at row {raw['source_row']}")
    keys = ["source_row", "spell", "censor1"]
    if any(float(raw[key]) != float(actual[key]) for key in keys) or modeled["source_row"] != actual["source_row"]:
      raise ValueError("gamma residual source key mismatch")
    for field in (MODEL, "survivor", "conditional_cumulative_hazard"):
      near(actual[field], modeled[field], (actual["source_row"], field), True)
    independent.append({**{key: raw[key] for key in keys}, MODEL: modeled[MODEL]})
  input_path = root / "independent_residuals.csv"
  with input_path.open("w", newline="") as stream:
    writer = csv.DictWriter(stream, fieldnames=list(independent[0]))
    writer.writeheader()
    writer.writerows(independent)
  return len(gates), input_path


def audit_failures(binary, root):
  for case in ("nonbinary_event", "occupied"):
    folder = root / case
    folder.mkdir()
    source = folder / "duration.csv"
    artifact = folder / RESIDUALS
    if case == "nonbinary_event":
      altered = rows(root / "duration.csv")
      altered[-1]["censor1"] = "2"
      with source.open("w", newline="") as stream:
        writer = csv.DictWriter(stream, fieldnames=list(altered[0]))
        writer.writeheader()
        writer.writerows(altered)
    else:
      source.write_bytes((root / "duration.csv").read_bytes())
      artifact.write_text("preserve the occupied output\n")
    before = source.read_bytes()
    result = subprocess.run([binary, "--json", "-f", SCRIPT], cwd=folder, capture_output=True)
    entries = list(map(json.loads, result.stdout.splitlines()))
    expected = "sql failed" if case == "nonbinary_event" else "already exists"
    count = sum(entry.get("result_type") == "NbregResult" for entry in entries)
    expected_count = 1 if case == "occupied" else 0
    if (not result.returncode or expected not in entries[-1]["error"]["message"]
        or count != expected_count or source.read_bytes() != before):
      raise ValueError(f"{case}: gamma script did not preserve input or the fit boundary")
    outputs = tuple(name for name in ARTIFACTS if (folder / name).exists())
    if (case == "occupied" and (outputs != (RESIDUALS,) or artifact.read_text() != "preserve the occupied output\n")
        or case == "nonbinary_event" and outputs):
      raise ValueError(f"{case}: gamma script changed its outputs")


def main():
  parser = argparse.ArgumentParser(description=__doc__)
  parser.add_argument("binary", type=Path)
  parser.add_argument("author_directory", type=Path)
  parser.add_argument("fresh_output_directory", type=Path)
  args = parser.parse_args()
  author, root, binary = args.author_directory.resolve(), args.fresh_output_directory.resolve(), args.binary.resolve()
  for name, expected in SOURCES.items():
    if hashlib.sha256((author / name).read_bytes()).hexdigest() != expected:
      raise ValueError(f"{name}: author SHA-256 mismatch")
  root.mkdir()
  original = author / "ema1996.dta"
  subprocess.run(["Rscript", DURATION / "prepare.R", original, root / "duration.csv"], check=True)
  fit = native_fit(run(binary, root, "--json", SCRIPT))
  native = rows(root / RESIDUALS)
  fit["cox_snell_max"] = max(float(row[MODEL]) for row in native)
  printed, differences = audit_author(fit, native, (author / "mma18p1heterogeneity.txt").read_text())
  gates, independent = audit_reference(root, original, fit, native)
  curves = audit_curves(root, independent, CURVES, (MODEL,))
  vertices = audit_svg(root / FIGURE, curves)
  text = root / "text"
  text.mkdir()
  (text / "duration.csv").write_bytes((root / "duration.csv").read_bytes())
  run(binary, text, "--text", SCRIPT)
  if any((text / name).read_bytes() != (root / name).read_bytes() for name in ARTIFACTS):
    raise ValueError("text and JSON gamma prediction or figure bytes differ")
  audit_failures(binary, root)
  print(f"{gates} R fit fields, {3 * len(native)} predictions, {len(curves)} KM rows, "
        f"{vertices} SVG vertices and {printed - len(differences)} printed author quantities pass")
  print(f"Detailed author fields beyond displayed rounding: {len(differences)}; "
        f"maximum absolute difference {max((error for _, error in differences), default=0.0):.3g}")


if __name__ == "__main__":
  main()
