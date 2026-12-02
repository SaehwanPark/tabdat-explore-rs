#!/usr/bin/env python3
"""Check the Chapter 19 Weibull fits, predictions and author table."""

import argparse
from decimal import Decimal
import hashlib
import json
import math
from pathlib import Path
import re
import subprocess

from verify_cox import ALIASES, CASES, COEFFICIENT_FIELDS, DURATION, HERE, SOURCES, near, rounded, rows


EXPORT = "competing_weibull_predictions.csv"


def verify_author(fits, log):
  detailed = log.split("Weibull regression -- log relative-hazard form")[1:4]
  terms = []
  count = 0
  detailed_differences = []
  for i, (fit, block) in enumerate(zip(fits, detailed, strict=True), 1):
    block = block.split(f". estimates store bweibr{i}", 1)[0]
    by_name = {row["name"]: row for row in fit["coefficients"]}
    terms.append(by_name)
    shape = fit["shape"]
    seen = set()
    for line in block.splitlines():
      label, pipe, printed = line.partition("|")
      if not pipe:
        continue
      name = ALIASES.get(label.strip(), label.strip())
      name = "intercept" if name == "_cons" else name
      if name in by_name:
        expected = [by_name[name][field] for field in COEFFICIENT_FIELDS]
        seen.add(name)
      elif name == "/ln_p":
        expected = [shape[field] for field in ("log_value", "log_standard_error", "log_statistic", "log_p_value")]
        expected += [math.log(shape[field]) for field in ("confidence_lower", "confidence_upper")]
      elif name == "p":
        expected = [shape[field] for field in ("value", "standard_error", "confidence_lower", "confidence_upper")]
      elif name == "1/p":
        expected = [1 / shape["value"], shape["log_standard_error"] / shape["value"],
                    1 / shape["confidence_upper"], 1 / shape["confidence_lower"]]
      else:
        continue
      for value, text in zip(expected, printed.split(), strict=True):
        error = abs(value - float(text))
        if error > 0.500000001 * 10.0 ** Decimal(text).as_tuple().exponent:
          detailed_differences.append(error)
        count += 1
    if seen != set(by_name) or len(seen) != 41:
      raise ValueError(f"censor{i}: incomplete author coefficients")
    for pattern, value in [(r"Log pseudo-likelihood", fit["normalized_log_likelihood"]),
                           (r"Wald chi2\(40\)", fit["omnibus_wald"]["statistic"])]:
      rounded(value, re.search(pattern + r"\s*=\s*([-\d.]+)", block)[1])
      count += 1

  compact = log.split(". estimates table bweibr1 bweibr2 bweibr3,", 1)[1].split("legend: b/se", 1)[0]
  previous = None
  for line in compact.splitlines():
    label, pipe, printed = line.partition("|")
    name = ALIASES.get(label.strip(), label.strip())
    if not pipe or len(printed.split()) != 3:
      continue
    if name in {*ALIASES.values(), "tenure"}:
      previous = name
      expected = [table[name]["value"] for table in terms]
    elif not name and previous:
      expected = [table[previous]["standard_error"] for table in terms]
      previous = None
    elif name in ("N", "ll"):
      field = "observation_count" if name == "N" else "normalized_log_likelihood"
      expected = [fit[field] for fit in fits]
    else:
      continue
    for value, text in zip(expected, printed.split(), strict=True):
      rounded(value, text)
      count += 1
  if count != 834:
    raise ValueError(f"expected 834 author fields, found {count}")
  return count - len(detailed_differences), len(detailed_differences), max(detailed_differences, default=0.0)


def verify_r(fits, root, original):
  source = rows(root / "duration.csv")
  pred = rows(root / EXPORT)
  keys = ["source_row", "spell", "censor1", "censor2", "censor3", "censor4"]
  expected_keys = list(range(1, 3344))
  if [int(row["source_row"]) for row in pred] != expected_keys:
    raise ValueError("prediction sample keys differ from DTA")
  for raw, exported in zip(source, pred, strict=True):
    if any(float(raw[key]) != float(exported[key]) for key in keys):
      raise ValueError(f"source key or response changed at row {raw['source_row']}")
  gates = 0
  for i, ((cause, failure_count), fit) in enumerate(zip(CASES, fits, strict=True), 1):
    event = f"censor{i}"
    if (fit["failure_variable"] != event or fit["failure_count"] != failure_count
        or fit["observation_count"] != 3343 or not fit["robust"] or not fit["include_intercept"]
        or fit["sample"]["retained_indices"] != list(range(3343))):
      raise ValueError(f"{event}: wrong fit sample or specification")
    ref = root / event
    subprocess.run(["Rscript", DURATION / "weibull_reference.R", root / "duration.csv", ref, original, event], check=True)
    for gate in rows(ref / "robust.csv"):
      value = fit
      for part in gate["path"].strip("/").split("/"):
        value = value[int(part)] if isinstance(value, list) else value[part]
      near(value, gate["value"], (event, gate["path"]), gate["path"].endswith("p_value"))
      gates += 1
    for actual, expected in zip(pred, rows(ref / "predictions.csv"), strict=True):
      if int(actual["source_row"]) != int(expected["source_row"]):
        raise ValueError(f"{event}: independent prediction order changed")
      for native, reference in [("xb", "xb"), ("h", "cumulative_hazard"), ("survival", "net_survival")]:
        near(actual[f"{cause}_{native}"], expected[reference], (event, native), float(expected[reference]) > 0 and native != "xb")
  for actual, expected in zip(source, rows(root / "censor1" / "source_hex.csv"), strict=True):
    if actual.keys() != expected.keys() or any(float(value) != float.fromhex(expected[name]) for name, value in actual.items()):
      raise ValueError(f"lossy DTA input conversion at row {actual['source_row']}")
  return gates


def run(binary, root, mode):
  result = root / ("native.jsonl" if mode == "--json" else "native.txt")
  with result.open("w") as file:
    subprocess.run([binary, mode, "-f", HERE / "weibull.td"], cwd=root, stdout=file, check=True)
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
  fits = [entry["data"] for entry in map(json.loads, run(binary, out, "--json").splitlines())
          if entry["result_type"] == "WeibullResult"]
  printed, different, maximum = verify_author(fits, (author / "mma19p1comprisks.txt").read_text())
  checked = verify_r(fits, out, original)
  text = out / "text"
  text.mkdir()
  (text / "duration.csv").write_bytes((out / "duration.csv").read_bytes())
  run(binary, text, "--text")
  if (text / EXPORT).read_bytes() != (out / EXPORT).read_bytes():
    raise ValueError("text and JSON prediction bytes differ")
  print(f"Three Weibull fits: {checked} R fields, {3343 * 9} predictions and {printed} printed author quantities pass")
  print(f"Detailed author values beyond displayed rounding: {different}; maximum absolute difference {maximum:.3g}")


if __name__ == "__main__":
  main()
