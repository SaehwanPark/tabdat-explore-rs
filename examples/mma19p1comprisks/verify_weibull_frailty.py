#!/usr/bin/env python3
"""Audit the three Weibull inverse-Gaussian frailty columns of Table 19.3."""

import argparse
from decimal import Decimal
import hashlib
import json
import math
from pathlib import Path
import re
import subprocess

from verify_cox import ALIASES, CASES, COEFFICIENT_FIELDS, DURATION, HERE, SOURCES, near, rounded, rows


EXPORT = "competing_weibull_frailty_predictions.csv"


def verify_author(fits, log):
  blocks = log.split("Weibull regression -- log relative-hazard form")[4:7]
  coefficients = []
  differences = []
  detailed_count = 0
  for i, (fit, block) in enumerate(zip(fits, blocks, strict=True), 1):
    block = block.split(f". estimates store bweibigr{i}", 1)[0]
    if "Inverse-Gaussian frailty" not in block:
      raise ValueError(f"censor{i}: expected an author frailty table")
    terms = {row["name"]: row for row in fit["coefficients"]}
    coefficients.append(terms)
    shape, frailty = fit["shape"], fit["inverse_gaussian_frailty"]
    z = frailty["log_variance"] / frailty["log_standard_error"]
    positive_fields = ("standard_error", "confidence_lower", "confidence_upper")
    ancillary = {
      "/ln_p": [shape[field] for field in ("log_value", "log_standard_error", "log_statistic", "log_p_value")]
        + [math.log(shape[field]) for field in positive_fields[1:]],
      "p": [shape["value"]] + [shape[field] for field in positive_fields],
      "1/p": [
        1 / shape["value"], shape["log_standard_error"] / shape["value"],
        1 / shape["confidence_upper"], 1 / shape["confidence_lower"],
      ],
      "/ln_the": [
        frailty["log_variance"], frailty["log_standard_error"], z, math.erfc(abs(z) / math.sqrt(2)),
        math.log(frailty["confidence_lower"]), math.log(frailty["confidence_upper"]),
      ],
      "theta": [frailty["variance"]] + [frailty[field] for field in positive_fields],
    }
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
          differences.append(error)
        detailed_count += 1
    if seen != set(terms) | set(ancillary) or len(terms) != 41:
      raise ValueError(f"censor{i}: missing author coefficients or ancillary parameters")
    for pattern, value in [
      (r"No\. of subjects", fit["observation_count"]),
      (r"Number of obs", fit["observation_count"]),
      (r"No\. of failures", fit["failure_count"]),
      (r"Time at risk", 20887),
      (r"Log pseudo-likelihood", fit["normalized_log_likelihood"]),
      (r"Wald chi2\(40\)", fit["omnibus_wald"]["statistic"]),
      (r"Prob > chi2", fit["omnibus_wald"]["p_value"]),
    ]:
      rounded(value, re.search(pattern + r"\s*=\s*([-\d.]+)", block)[1])
      detailed_count += 1

  compact = log.split(". estimates table bweibigr1 bweibigr2 bweibigr3,", 1)[1].split("legend: b/se", 1)[0]
  previous = None
  compact_count = 0
  for line in compact.splitlines():
    label, pipe, printed = line.partition("|")
    name = ALIASES.get(label.strip(), label.strip())
    if not pipe or len(printed.split()) != 3:
      continue
    if name in {*ALIASES.values(), "tenure"}:
      previous = name
      expected = [terms[name]["value"] for terms in coefficients]
    elif not name and previous:
      expected = [terms[previous]["standard_error"] for terms in coefficients]
      previous = None
    elif name in ("N", "ll"):
      field = "observation_count" if name == "N" else "normalized_log_likelihood"
      expected = [fit[field] for fit in fits]
    else:
      continue
    for value, displayed in zip(expected, printed.split(), strict=True):
      rounded(value, displayed)
      compact_count += 1
  if detailed_count != 831 or compact_count != 48:
    raise ValueError(f"incomplete author fields: {detailed_count} detailed, {compact_count} compact")
  return detailed_count + compact_count, differences


def run(binary, root, script, mode):
  result = root / ("native.jsonl" if mode == "--json" else "native.txt")
  with result.open("w") as file:
    subprocess.run([binary, mode, "-f", script], cwd=root, stdout=file, check=True)
  if mode == "--json":
    return [entry["data"] for entry in map(json.loads, result.read_text().splitlines())
            if entry["result_type"] == "WeibullResult"]


def verify_reference(fits, model_fits, root, original):
  source = rows(root / "duration.csv")
  predictions = rows(root / EXPORT)
  keys = ["source_row", "spell", "censor1", "censor2", "censor3", "censor4"]
  if [int(row["source_row"]) for row in predictions] != list(range(1, 3344)):
    raise ValueError("prediction sample keys differ from DTA")
  for raw, exported in zip(source, predictions, strict=True):
    if any(float(raw[key]) != float(exported[key]) for key in keys):
      raise ValueError(f"source key or response changed at row {raw['source_row']}")
  gate_count = 0
  for i, ((cause, failure_count), robust, model) in enumerate(zip(CASES, fits, model_fits, strict=True), 1):
    event = f"censor{i}"
    ref = root / event
    subprocess.run(["Rscript", DURATION / "weibull_frailty_reference.R", root / "duration.csv", ref, original, event], check=True)
    names = (ref / "parameter_names.txt").read_text().splitlines()
    for fit, label in [(robust, "robust"), (model, "model_based")]:
      if (fit["failure_variable"] != event or fit["failure_count"] != failure_count
          or fit["observation_count"] != 3343 or fit["robust"] != (label == "robust") or not fit["include_intercept"]
          or fit["sample"]["retained_indices"] != list(range(3343))
          or fit["covariance_parameter_names"] != names or len(names) != 43
          or fit["frailty"] != "inverse_gaussian_unshared_mean_one"):
        raise ValueError(f"{event}: wrong {label} fit sample or specification")
      gates = rows(ref / f"{label}.csv")
      covariance_count = sum(gate["path"].startswith("/covariance_matrix/") for gate in gates)
      if covariance_count != 43 * 43:
        raise ValueError(f"{event}: incomplete {label} covariance")
      for gate in gates:
        value = fit
        for part in gate["path"].strip("/").split("/"):
          value = value[int(part)] if isinstance(value, list) else value[part]
        near(value, gate["value"], (event, label, gate["path"]), gate["path"].endswith("p_value"))
        gate_count += 1
    for actual, expected in zip(predictions, rows(ref / "predictions.csv"), strict=True):
      if int(actual["source_row"]) != int(expected["source_row"]):
        raise ValueError(f"{event}: independent prediction order changed")
      for field, reference in [
        ("xb", "xb"),
        ("hazard", "marginal_hazard"),
        ("h", "marginal_cumulative_hazard"),
        ("survival", "marginal_survival"),
      ]:
        near(actual[f"{cause}_{field}"], expected[reference], (event, field), field != "xb")
  for actual, expected in zip(source, rows(root / "censor1" / "source_hex.csv"), strict=True):
    if actual.keys() != expected.keys() or any(float(value) != float.fromhex(expected[name]) for name, value in actual.items()):
      raise ValueError(f"lossy DTA input conversion at row {actual['source_row']}")
  return gate_count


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
  script = HERE / "weibull_frailty.td"
  fits = run(binary, out, script, "--json")
  count, differences = verify_author(fits, (author / "mma19p1comprisks.txt").read_text())
  plain, model = out / "text", out / "model"
  for folder in (plain, model):
    folder.mkdir()
    (folder / "duration.csv").write_bytes((out / "duration.csv").read_bytes())
  model_script = model / "weibull_frailty.td"
  model_script.write_text(script.read_text().replace("frailty(invgauss) robust", "frailty(invgauss)"))
  model_fits = run(binary, model, model_script, "--json")
  run(binary, plain, script, "--text")
  for folder in (plain, model):
    if (folder / EXPORT).read_bytes() != (out / EXPORT).read_bytes():
      raise ValueError(f"prediction bytes differ in {folder.name} run")
  checked = verify_reference(fits, model_fits, out, original)
  print(f"Three frailty fits: {checked} R fields, {3343 * 12} predictions and "
        f"{count - len(differences)} printed author quantities pass")
  print(f"Detailed author values beyond displayed rounding: {len(differences)}; "
        f"maximum absolute difference {max(differences, default=0.0):.3g}")


if __name__ == "__main__":
  main()
