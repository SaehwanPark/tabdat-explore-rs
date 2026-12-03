#!/usr/bin/env python3
"""Audit the original displaced-worker competing incidence against R."""

import argparse
import csv
import json
import math
from pathlib import Path
import subprocess

HERE = Path(__file__).resolve().parent
PREPARE = HERE.parent / "mma17p4duration" / "prepare.R"


def main():
  parser = argparse.ArgumentParser(description=__doc__)
  parser.add_argument("tabdat", type=Path)
  parser.add_argument("source", type=Path, help="authors' ema1996.dta")
  parser.add_argument("output", type=Path)
  args = parser.parse_args()
  source, output = args.source.resolve(), args.output.resolve()
  output.mkdir()
  subprocess.run(["Rscript", str(PREPARE), str(source), str(output / "duration.csv")], check=True)
  reference = output / "cif-reference.csv"
  subprocess.run(["Rscript", str(HERE / "cif_reference.R"), str(source), str(reference)], check=True)
  result = subprocess.run([str(args.tabdat.resolve()), "--json", "-f", str(HERE / "cif.td")],
    cwd=output, capture_output=True, text=True, check=True)
  (output / "native.jsonl").write_text(result.stdout)
  report, = [record["data"] for record in map(json.loads, result.stdout.splitlines())
    if record["result_type"] == "CompetingIncidenceResult"]
  if (report["candidate_rows"], report["retained_rows"], report["causes"]) != (3343, 3343, [1, 2, 3]):
    raise ValueError("the sample counts or cause codes differ")
  if (report["time_variable"], report["cause_variable"]) != ("spell", "event_code"):
    raise ValueError("unexpected source variable names")

  largest = 0.0

  def close(actual, reference, label):
    nonlocal largest
    expected = float(reference)
    if not math.isclose(actual, expected, rel_tol=2e-11, abs_tol=2e-12):
      raise ValueError(f"{label}: native {actual}, R {expected}")
    largest = max(largest, abs(actual - expected))

  with reference.open(newline="") as reference_file:
    expected_rows = list(csv.DictReader(reference_file))
  if len(expected_rows) != 28:
    raise ValueError("unexpected number of distinct exit times")
  for step, expected in zip(report["steps"], expected_rows, strict=True):
    if (step["time"], step["at_risk"], step["censored"]) != (
        float(expected["time"]), int(expected["at_risk"]), int(expected["censored"])):
      raise ValueError("an exit time, risk set or censor count differs")
    close(step["survival"], expected["survival"], "event-free probability")
    close(step["survival_standard_error"], expected["survival_se"], "event-free SE")
    for cause, incidence in zip(report["causes"], step["incidence"], strict=True):
      if incidence["events"] != int(expected[f"events_{cause}"]):
        raise ValueError(f"cause {cause} event count differs")
      close(incidence["probability"], expected[f"cif_{cause}"], f"cause {cause} incidence")
      close(incidence["standard_error"], expected[f"cif_se_{cause}"], f"cause {cause} SE")
    close(step["survival"] + sum(event["probability"] for event in step["incidence"]),
      1.0, "state probability sum")

  if [sum(step["incidence"][i]["events"] for step in report["steps"])
      for i in range(3)] != [1073, 339, 574]:
    raise ValueError("exits by cause differ from the original data")
  print(f"PASS: 3343 original spells, 28 exact risk sets, "
    f"224 probabilities and standard errors, max R difference {largest:.3g}")


if __name__ == "__main__":
  main()
