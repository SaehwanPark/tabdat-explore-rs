#!/usr/bin/env python3
"""Verify all eight published Chapter 27 normal-imputation inputs."""

import argparse
import csv
import hashlib
import json
from pathlib import Path
import subprocess
import sys


# Each entry pins the file bytes, missing per predictor, joint missingness
# and, for logit, the observed event count.
CASES = {
  "linear1": ("a2a58a2548096fff062d9c7ff3cb820785a39c70f55a3e34abe1eb5c256d7283", 100, 12, None),
  "linear2": ("7f1662ba056298aafebcf72d0dbc54f49eac839df942de4cf033c527a7417bd2", 250, 64, None),
  "linear3": ("d68cd8b77d0a244092959f4819179e330c5ff40d3ae48a3c983fe884db43d1c6", 100, 12, None),
  "linear4": ("f727f69ade594b5d35a8f43769bad0566f5df1334e4fadad94298a5051ee924e", 250, 64, None),
  "logit1": ("e6a3e2a9cdec6c8dffc60db6fcb0c76c9e8d1a46d8ac81834ff7888155494fc8", 100, 13, 394),
  "logit2": ("bc39894551dbd5876853ffae4d1dce05983fb9b87fc24ffadc9e95a9ad822acf", 250, 72, 394),
  "logit3": ("f62ffdf50be7a5dceaeb99f0c765a9ff5f959d68c28c08f2eca450d45cfe2cd6", 100, 13, 395),
  "logit4": ("61377ac0d81856601375dab63eef052ce3071bf04fd6dfc46185eb107f406137", 250, 72, 395),
}
HERE = Path(__file__).resolve().parent


def run(*command, **kwargs):
  subprocess.run(command, check=True, **kwargs)


def check_source(prepared, raw, missing, both, events):
  source = [line.split() for line in raw.decode("ascii").splitlines()]
  with prepared.open(newline="") as file:
    converted = csv.reader(file)
    if next(converted) != ["source_row", "y", "x1", "x2"]:
      raise ValueError(f"{prepared}: unexpected input schema")
    expected = [[str(i), *("" if x == "." else x for x in row)]
                for i, row in enumerate(source, 1)]
    if list(converted) != expected:
      raise ValueError(f"{prepared}: changed source values or order")
  counts = (len(source), sum(row[1] == "." for row in source),
            sum(row[2] == "." for row in source), sum(row[1:] == [".", "."] for row in source))
  if counts != (1000, missing, missing, both):
    raise ValueError(f"{prepared}: unexpected missingness counts {counts}")
  if events is not None and sum(float(row[0]) for row in source) != events:
    raise ValueError(f"{prepared}: unexpected event count")


def verify_case(binary, source, raw, work, missing, both, events):
  ols = events is None
  analysis = "ols" if ols else "logit"
  pool = "barnard_rubin" if ols else "rubin"
  generation = HERE / "normal_mi.td" if ols else HERE.parent / "mma27p3milogit" / "normal_mi_logit.td"
  scripts = [(generation, "generation"), (HERE / f"{pool}_pooling.td", "out")]
  work.mkdir()
  prepared = work / "missing.csv"
  run("sh", HERE / "prepare.sh", source, prepared)
  check_source(prepared, raw, missing, both, events)
  text = work / "text"
  text.mkdir()
  (text / "missing.csv").write_bytes(prepared.read_bytes())
  for mode, folder, extension in [("--json", work, "jsonl"), ("--text", text, "txt")]:
    for script, name in scripts:
      with (folder / f"{name}.{extension}").open("w") as output:
        run(binary, mode, "-f", script, cwd=folder, stdout=output)
  results = [json.loads(line) for line in (work / "generation.jsonl").read_text().splitlines()]
  result, = [event["data"] for event in results
             if event["result_type"] == "GaussianImputationResult" and event["schema_version"] == 1]
  fields = {
    "analysis": analysis, "input_rows": 1000, "complete_cases": 1000 - 2 * missing + both,
    "missing_first_predictor": missing, "missing_second_predictor": missing,
    "missing_both_predictors": both, "imputations": 10, "burnin": 500,
    "thin": 1000, "sweeps": 9501, "seed": "1401",
  }
  for name, expected in fields.items():
    if result[name] != expected:
      raise ValueError(f"{source.name}: {name} is {result[name]}, expected {expected}")
  for name in ("completed.csv", "estimates.csv", f"{pool}_marginal_report.csv"):
    if (work / name).read_bytes() != (text / name).read_bytes():
      raise ValueError(f"{source.name}: {name} differs by output mode")
  run("Rscript", HERE / "normal_mi_reference.R", prepared, work / "completed.csv",
      work / "reference", work / "estimates.csv", analysis)
  same_fits = work / "same_fits"
  run("Rscript", HERE / f"{pool}_reference.R", work / "estimates.csv", same_fits)
  run(sys.executable, HERE / f"check_{pool}.py", work, same_fits, "--synthetic")


def main():
  parser = argparse.ArgumentParser(description=__doc__)
  parser.add_argument("binary", type=Path)
  parser.add_argument("source_directory", type=Path)
  parser.add_argument("fresh_output_directory", type=Path)
  args = parser.parse_args()
  sources = []
  for case, (digest, missing, both, events) in CASES.items():
    source = args.source_directory / f"mma27{case}.asc"
    raw = source.read_bytes()
    if hashlib.sha256(raw).hexdigest() != digest:
      raise ValueError(f"{source}: author SHA-256 mismatch")
    sources.append((case, source, raw, missing, both, events))
  args.fresh_output_directory.mkdir()
  for case, source, raw, missing, both, events in sources:
    print(f"Verifying {source.name}", flush=True)
    verify_case(args.binary.resolve(), source, raw, args.fresh_output_directory / case,
                missing, both, events)


if __name__ == "__main__":
  main()
