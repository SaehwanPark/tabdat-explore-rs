#!/usr/bin/env python3
"""Audit the three cause-specific exponential columns in Table 19.2."""

import argparse
from decimal import Decimal
import hashlib
import json
import math
from pathlib import Path
import re
import subprocess

from verify_cox import ALIASES, CASES, COEFFICIENT_FIELDS, DURATION, HERE, SOURCES, near, rounded, rows


EXPORT = "competing_exponential_predictions.csv"


def verify_author(fits, log):
  detailed = log.split("Exponential regression -- log relative-hazard form")[1:4]
  coefficients = []
  count = 0
  differences = []
  for i, (fit, block) in enumerate(zip(fits, detailed, strict=True), 1):
    block = block.split(f". estimates store bexpr{i}", 1)[0]
    terms = {row["name"]: row for row in fit["coefficients"]}
    coefficients.append(terms)
    seen = set()
    for line in block.splitlines():
      label, pipe, printed = line.partition("|")
      name = ALIASES.get(label.strip(), label.strip())
      name = "intercept" if name == "_cons" else name
      if not pipe or name not in terms:
        continue
      seen.add(name)
      for field, displayed in zip(COEFFICIENT_FIELDS, printed.split(), strict=True):
        error = abs(terms[name][field] - float(displayed))
        if error > 0.500000001 * 10.0 ** Decimal(displayed).as_tuple().exponent:
          differences.append((fit["outcome"], name, field, error))
        count += 1
    if seen != set(terms) or len(seen) != 41:
      raise ValueError(f"censor{i}: incomplete author coefficients")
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

  compact = log.split(". estimates table bexpr1 bexpr2 bexpr3,", 1)[1].split("legend: b/se", 1)[0]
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
      field = "observation_count" if name == "N" else "log_likelihood"
      expected = [fit[field] for fit in fits]
    else:
      continue
    for value, displayed in zip(expected, printed.split(), strict=True):
      rounded(value, displayed)
      compact_count += 1
  if count != 759 or compact_count != 48:
    raise ValueError(f"incomplete author fields: {count} detailed, {compact_count} compact")
  return count + compact_count, differences


def verify_r(fits, audit, root, original):
  source = rows(root / "duration.csv")
  pred = rows(root / EXPORT)
  keys = ["source_row", "spell", "censor1", "censor2", "censor3", "censor4"]
  if [int(row["source_row"]) for row in pred] != list(range(1, 3344)):
    raise ValueError("prediction sample keys differ from DTA")
  for raw, exported in zip(source, pred, strict=True):
    if any(float(raw[key]) != float(exported[key]) for key in keys):
      raise ValueError(f"source key or response changed at row {raw['source_row']}")
  for field, expected in zip(
    ["spells", "full_time_events", "part_time_events", "unknown_job_events",
     "still_jobless", "uncoded_status", "intervals_at_risk"],
    [3343, 1073, 339, 574, 1255, 102, 20887],
    strict=True,
  ):
    if audit[field] != expected:
      raise ValueError(f"incorrect cohort audit field {field}")

  gates = 0
  for i, ((cause, failure_count), fit) in enumerate(zip(CASES, fits, strict=True), 1):
    event = f"censor{i}"
    sample = fit["sample"]
    if (fit["outcome"] != event or fit["count_sum"] != failure_count or fit["zero_count"] != 3343 - failure_count
        or fit["observation_count"] != 3343 or fit["df_residual"] != 3302
        or fit["offset_variable"] != "log_spell" or fit["offset_coefficient"] != 1
        or fit["covariance"] != "robust_sandwich_n_over_n_minus_1"
        or fit["reference_distribution"] != "asymptotic_standard_normal"
        or not fit["include_intercept"] or not fit["converged"]
        or sample["retained_indices"] != list(range(3343))):
      raise ValueError(f"{event}: wrong fit sample or specification")
    ref = root / event
    subprocess.run(["Rscript", DURATION / "reference.R", root / "duration.csv", ref, original, event], check=True)
    names = (ref / "parameter_names.txt").read_text().splitlines()
    if (len(names) != 41 or fit["predictors"] != names[1:]
        or fit["covariance_parameter_names"] != names
        or [coefficient["name"] for coefficient in fit["coefficients"]] != names):
      raise ValueError(f"{event}: wrong predictor or covariance order")
    offset = math.fsum(float(row[event]) * math.log(float(row["spell"])) for row in source)
    near(audit[f"{cause}_likelihood_offset"], offset, (event, "likelihood offset"))
    density = fit["log_likelihood"] - offset
    reference_gates = rows(ref / "reference.csv")
    if len(reference_gates) != 1936:
      raise ValueError(f"{event}: incomplete R fit fields")
    for gate in reference_gates:
      value = dict(fit, duration_density_log_likelihood=density)
      for part in gate["path"].strip("/").split("/"):
        value = value[int(part)] if isinstance(value, list) else value[part]
      near(value, gate["value"], (event, gate["path"]), gate["path"].endswith("/p_value"))
      gates += 1
    for actual, expected in zip(pred, rows(ref / "predictions.csv"), strict=True):
      if int(actual["source_row"]) != int(expected["source_row"]):
        raise ValueError(f"{event}: independent prediction order changed")
      xb = float(expected["log_cumulative_hazard"]) - float(expected["log_spell"])
      label = (event, actual["source_row"])
      near(actual[f"{cause}_xb"], xb, (*label, "xb"))
      near(actual[f"{cause}_h"], expected["cumulative_hazard"], (*label, "h"), True)
      near(actual[f"{cause}_survival"], expected["net_survival"], (*label, "survival"), True)
  for actual, expected in zip(source, rows(root / "censor1" / "source_hex.csv"), strict=True):
    if actual.keys() != expected.keys() or any(float(value) != float.fromhex(expected[name]) for name, value in actual.items()):
      raise ValueError(f"lossy DTA input conversion at row {actual['source_row']}")
  return gates


def run(binary, root, mode):
  result = root / ("native.jsonl" if mode == "--json" else "native.txt")
  with result.open("w") as file:
    subprocess.run([binary, mode, "-f", HERE / "exponential.td"], cwd=root, stdout=file, check=True)
  return result.read_text()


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
  entries = list(map(json.loads, run(binary, out, "--json").splitlines()))
  fits = [entry["data"] for entry in entries if entry["result_type"] == "PoissonResult"]
  cohort, = [entry["data"] for entry in entries if entry["result_type"] == "TableResult"]
  audit = dict(zip(cohort["headers"], cohort["rows"][0], strict=True))
  checked = verify_r(fits, audit, out, original)
  printed, differences = verify_author(fits, (author / "mma19p1comprisks.txt").read_text())
  plain = out / "text"
  plain.mkdir()
  (plain / "duration.csv").write_bytes((out / "duration.csv").read_bytes())
  run(binary, plain, "--text")
  if (plain / EXPORT).read_bytes() != (out / EXPORT).read_bytes():
    raise ValueError("text and JSON prediction bytes differ")
  print(f"Three exponential fits: {checked} R fields, {3343 * 9} predictions and "
        f"{printed - len(differences)} printed author quantities pass")
  print(f"Detailed author values beyond displayed rounding: {len(differences)}; "
        f"maximum absolute difference {max((error for *_, error in differences), default=0.0):.3g}")


if __name__ == "__main__":
  main()
