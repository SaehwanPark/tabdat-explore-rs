#!/usr/bin/env python3
"""Check the eight Chapter 27 diagnostic traces against R posterior."""

import argparse
import csv
import hashlib
import json
import math
import os
from pathlib import Path

from verify_cases import CASES, check_source, run


HERE = Path(__file__).resolve().parent
NAMES = ["mean_y", "mean_x1", "mean_x2", "sd_y", "sd_x1", "sd_x2", "cor_y_x1", "cor_y_x2", "cor_x1_x2"]
HEADER = ["chain", "sweep", *NAMES]
METRICS = ["r_hat", "ess_bulk", "ess_tail"]
DRAWS = 1000
TRACE = "chain_trace.csv"
PRIMARY_EXPORTS = ["completed.csv", "estimates.csv"]


def check_trace(work, report, r_env):
  columns = [{"name": name, "data_type": kind} for name, kind in
             zip(HEADER, ["BIGINT"] * 2 + ["DOUBLE"] * len(NAMES), strict=True)]
  if (report["chains"] != 4 or report["draws_per_chain"] != DRAWS
      or report["variables"] != ["y", "x1missing", "x2missing"]
      or report["parameter_names"] != NAMES
      or report["trace"]["columns"] != columns or report["trace"]["row_count"] != 4 * DRAWS
      or report["trace"]["path"] != "chain_trace"):
    raise ValueError(f"{work}: invalid native diagnostic metadata")

  # Base R's decimal CSV importer can differ by one ULP from nearest-binary64
  # conversion. Hexadecimal floats preserve those exact bits for folded ranks.
  hex_trace = work / "trace_hex.csv"
  with (work / TRACE).open(newline="") as source, hex_trace.open("w", newline="") as dest:
    reader = csv.reader(source)
    writer = csv.writer(dest)
    if next(reader) != HEADER:
      raise ValueError(f"{work}: unexpected trace schema")
    writer.writerow(HEADER)
    expected_keys = [(chain, 501 + draw) for chain in range(1, 5) for draw in range(DRAWS)]
    for (chain, sweep), row in zip(expected_keys, reader, strict=True):
      if row[:2] != [str(chain), str(sweep)] or len(row) != len(HEADER):
        raise ValueError(f"{work}: trace keys, order or width differ at ({chain}, {sweep})")
      values = [float(value) for value in row[2:]]
      if not all(map(math.isfinite, values)):
        raise ValueError(f"{work}: nonfinite trace at ({chain}, {sweep})")
      writer.writerow([*row[:2], *(value.hex() for value in values)])

  oracle = work / "r_metrics.csv"
  run("Rscript", "--vanilla", HERE / "diagnostic_reference.R", hex_trace, oracle, env=r_env)
  with oracle.open(newline="") as file:
    reader = csv.DictReader(file)
    if reader.fieldnames != ["parameter", *METRICS]:
      raise ValueError(f"{work}: unexpected R metric schema")
    references = list(reader)
  if [row["parameter"] for row in references] != NAMES:
    raise ValueError(f"{work}: unexpected R parameter order")
  errors = []
  for native, reference in zip(report["metrics"], references, strict=True):
    for field in METRICS:
      value = native[field]
      if value is None and not reference[field]:
        continue
      if value is None or not reference[field]:
        raise ValueError(f"{work}: {reference['parameter']} {field} availability differs")
      expected = float(reference[field])
      error = abs(value - expected) / max(1.0, abs(expected))
      if not math.isfinite(error) or error > 1e-8:
        raise ValueError(f"{work}: {reference['parameter']} {field}: {value} vs R {expected}")
      errors.append(error)
  return len(errors), max(errors, default=0.0)


def run_script(binary, folder, mode, script):
  out = folder / ("generation.jsonl" if mode == "--json" else "generation.txt")
  with out.open("w") as handle:
    run(binary, mode, "-f", script, cwd=folder, stdout=handle)
  if mode == "--json":
    fit, = (event["data"] for event in map(json.loads, out.read_text().splitlines())
            if event["result_type"] == "GaussianImputationResult" and event["schema_version"] == 1)
    return fit
  if "Gaussian imputation chain diagnostics" not in out.read_text():
    raise ValueError(f"{folder}: missing terminal diagnostics report")
  return None


def verify_case(binary, source, prepared_metadata, out, prior, r_env):
  _, missing, both, events = prepared_metadata
  base = (HERE / "normal_mi.td" if events is None else
          HERE.parent / "mma27p3milogit" / "normal_mi_logit.td")
  out.mkdir()
  data = out / "missing.csv"
  run("sh", HERE / "prepare.sh", source, data)
  check_source(data, source.read_bytes(), missing, both, events)
  diagnostic = out / "diagnostic.td"
  option = "into(mi_completed mi_estimates)"
  script = base.read_text()
  if script.count(option) != 1:
    raise ValueError(f"{base}: expected one Gaussian imputation command")
  diagnostic.write_text(script.replace(option, f"into(mi_completed mi_estimates chain_trace) diagnostics({DRAWS})")
                        + f"use chain_trace\nexport {TRACE}\n")
  fit = run_script(binary, out, "--json", diagnostic)
  text = out / "text"
  text.mkdir()
  (text / "missing.csv").write_bytes(data.read_bytes())
  run_script(binary, text, "--text", diagnostic)
  if prior is None:
    prior = out / "primary"
    prior.mkdir()
    (prior / "missing.csv").write_bytes(data.read_bytes())
    if "diagnostics" in run_script(binary, prior, "--json", base):
      raise ValueError(f"{base}: omitted diagnostics appeared in JSON")
  for name in [*PRIMARY_EXPORTS, TRACE]:
    native = (out / name).read_bytes()
    if native != (text / name).read_bytes() or (name != TRACE and native != (prior / name).read_bytes()):
      raise ValueError(f"{source.name}: {name} changed by diagnostics or output mode")
  count, error = check_trace(out, fit["diagnostics"], r_env)
  print(f"{source.name}: {4 * DRAWS} keyed draws, {count} R fields, maximum scaled error {error:.3g}", flush=True)


def main():
  parser = argparse.ArgumentParser(description=__doc__)
  parser.add_argument("binary", type=Path)
  parser.add_argument("source_directory", type=Path)
  parser.add_argument("fresh_output_directory", type=Path)
  parser.add_argument("--baseline-dir", type=Path, help="reuse previously audited primary exports")
  args = parser.parse_args()
  sources = {case: args.source_directory.resolve() / f"mma27{case}.asc" for case in CASES}
  for case, path in sources.items():
    if hashlib.sha256(path.read_bytes()).hexdigest() != CASES[case][0]:
      raise ValueError(f"{path}: author SHA-256 mismatch")
  args.fresh_output_directory.mkdir()
  for case, source in sources.items():
    prior = args.baseline_dir / case if args.baseline_dir is not None else None
    verify_case(args.binary.resolve(), source, CASES[case], args.fresh_output_directory.resolve() / case,
                prior, os.environ.copy())


if __name__ == "__main__":
  main()
