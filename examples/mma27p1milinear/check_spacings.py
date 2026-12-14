#!/usr/bin/env python3
"""Replay the four Chapter 27 spacings on the eight companion datasets."""

import argparse
import csv
import hashlib
import json
import math
from pathlib import Path

from check_listings import LISTINGS, check_listing
from verify_cases import CASES, HERE, check_joint, check_source, run


SPACINGS = (10, 1000, 5000, 10000)
NAMES = ("intercept", "x1missing", "x2missing")
FIT_FIELDS = ("imputation", "parameter", "estimate", "standard_error")
POOL_FIELDS = ("estimate", "standard_error", "within_variance", "between_variance",
               "total_variance", "change_from_10")


def rows(path, fields):
  with path.open(newline="") as file:
    reader = csv.DictReader(file)
    if reader.fieldnames != list(fields):
      raise ValueError(f"{path}: unexpected column order")
    result = list(reader)
    if any(None in row or None in row.values() for row in result):
      raise ValueError(f"{path}: wrong number of fields")
    return result


def generate(binary, source, work, analysis):
  work.mkdir()
  run("sh", HERE / "prepare.sh", source, work / "missing.csv")
  text = work / "text"
  text.mkdir()
  (text / "missing.csv").write_bytes((work / "missing.csv").read_bytes())
  for mode, directory, name in [("--json", work, "results.jsonl"), ("--text", text, "results.txt")]:
    with (directory / name).open("w") as output:
      run(binary, mode, "-f", HERE / f"spacing_{analysis}.td", cwd=directory, stdout=output)


def check_case(work, raw, missing, both, events):
  analysis = "ols" if events is None else "logit"
  prepared = work / "missing.csv"
  check_source(prepared, raw, missing, both, events)
  text = work / "text"
  exports = [f"completed{gap}.csv" for gap in SPACINGS]
  for name in [*exports, "missing.csv", "spacing_estimates.csv", "spacing_comparison.csv"]:
    if (work / name).read_bytes() != (text / name).read_bytes():
      raise ValueError(f"{work / name}: output modes disagree")
  if (text / "results.txt").read_text().count("D1 test of x1missing = x2missing = 0") != 4:
    raise ValueError(f"{work}: incomplete terminal reports")
  reports = [json.loads(line) for line in (work / "results.jsonl").read_text().splitlines()]
  runs = [row["data"] for row in reports if row["result_type"] == "GaussianImputationResult"
          and row["schema_version"] == 1]
  estimates = rows(work / "spacing_estimates.csv",
                   ("spacing", "imputation", "sweep", *FIT_FIELDS[1:]))
  if [(int(r["spacing"]), int(r["imputation"]), int(r["sweep"]), r["parameter"])
      for r in estimates] != [(g, i, 501 + (i - 1) * g, p)
                              for g in SPACINGS for i in range(1, 11) for p in NAMES]:
    raise ValueError(f"{work}: unexpected regression keys or sweep numbers")
  pooled = rows(work / "spacing_comparison.csv", ("spacing", "parameter", "m", *POOL_FIELDS))
  if [(int(r["spacing"]), r["parameter"], int(r["m"])) for r in pooled] != [
    (g, p, 10) for g in SPACINGS for p in NAMES
  ]:
    raise ValueError(f"{work}: unexpected pooled keys")
  saved = {}
  baseline = {}
  for index, (gap, result) in enumerate(zip(SPACINGS, runs, strict=True)):
    expected = {
      "analysis": analysis, "input_rows": 1000, "complete_cases": 1000 - 2 * missing + both,
      "missing_first_predictor": missing, "missing_second_predictor": missing,
      "missing_both_predictors": both, "imputations": 10, "burnin": 500,
      "thin": gap, "sweeps": 501 + 9 * gap, "seed": "1401",
    }
    for name, value in expected.items():
      if result[name] != value:
        raise ValueError(f"{work}: unexpected {name} at spacing {gap}")
    completed = work / exports[index]
    lines = completed.read_bytes().splitlines()[1:]
    for i in range(10):
      sweep = 501 + i * gap
      # Ignore just the imputation number, which depends on the spacing.
      sample = [row.split(b",", 1)[1] for row in lines[i * 1000:(i + 1) * 1000]]
      if saved.setdefault(sweep, sample) != sample:
        raise ValueError(f"{work}: different imputations for the same sweep {sweep}")

    native = work / f"fits{gap}.csv"
    reference = work / f"reference{gap}"
    extra = {"complete_df": 997} if analysis == "ols" else {}
    with native.open("x", newline="") as file:
      writer = csv.DictWriter(file, fieldnames=[*FIT_FIELDS, *extra])
      writer.writeheader()
      for row in estimates[index * 30:(index + 1) * 30]:
        writer.writerow({**{key: row[key] for key in FIT_FIELDS}, **extra})
    run("Rscript", HERE / "normal_mi_reference.R", prepared, completed,
        reference, native, analysis, "--joint")
    joint = result["joint"]
    check_joint(joint, reference)
    for j, name in enumerate(NAMES):
      estimate = joint["pooled_estimates"][j]
      within, between, total = (joint[f"{field}_covariance"][j][j]
                                for field in ("within", "between", "total"))
      change = estimate - baseline.setdefault(name, estimate)
      expected = (estimate, math.sqrt(total), within, between, total, change)
      for key, value in zip(POOL_FIELDS, expected, strict=True):
        actual = float(pooled[index * 3 + j][key])
        if not math.isclose(actual, value, abs_tol=1e-13, rel_tol=1e-13):
          raise ValueError(f"{work}: {gap} {name} {key} differs from joint result")
  if len(saved) != 32:
    raise ValueError(f"{work}: unexpected count of distinct saves")
  return pooled


def main():
  parser = argparse.ArgumentParser(description=__doc__)
  parser.add_argument("binary", type=Path)
  parser.add_argument("source_directory", type=Path)
  parser.add_argument("fresh_output_directory", type=Path)
  args = parser.parse_args()
  sources = {}
  for case, (digest, *counts) in CASES.items():
    source = args.source_directory / f"mma27{case}.asc"
    raw = source.read_bytes()
    if hashlib.sha256(raw).hexdigest() != digest:
      raise ValueError(f"{source}: author SHA-256 mismatch")
    sources[case] = (source, raw, counts)
  directory = args.fresh_output_directory.resolve()
  directory.mkdir()
  for case, (source, raw, counts) in sources.items():
    print(f"Checking {case}", flush=True)
    work = directory / case
    generate(args.binary.resolve(), source, work, "ols" if counts[-1] is None else "logit")
    pooled = check_case(work, raw, *counts)
    if case in LISTINGS:
      check_listing(args.source_directory, case, pooled)
    print(f"{case} maximum absolute shift from spacing 10 "
          f"{max(abs(float(r['change_from_10'])) for r in pooled):.6f}", flush=True)
  print("Verified 32 schedules, 320 completed-data regressions and 64 repeated saves.")


if __name__ == "__main__":
  main()
