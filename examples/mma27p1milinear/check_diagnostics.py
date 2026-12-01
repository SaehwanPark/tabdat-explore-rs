#!/usr/bin/env python3
"""Compare native Gaussian-chain diagnostics with an independent R posterior audit."""

from __future__ import annotations

import argparse
import csv
import hashlib
import importlib.util
import json
import math
import os
from pathlib import Path
import re
import subprocess
import tempfile


VARIABLES = [
  "mean_y", "mean_x1", "mean_x2", "sd_y", "sd_x1", "sd_x2",
  "cor_y_x1", "cor_y_x2", "cor_x1_x2",
]
TRACE_HEADER = ["chain", "sweep", *VARIABLES]
METRIC_FIELDS = ["r_hat", "ess_bulk", "ess_tail"]


def fail(message: str) -> None:
  raise AssertionError(message)


def integer(value: str, label: str) -> int:
  if not re.fullmatch(r"[0-9]+", value):
    fail(f"{label} is not a nonnegative integer: {value!r}")
  return int(value)


def read_trace(path: Path) -> list[dict[str, str]]:
  with path.open(newline="") as handle:
    reader = csv.DictReader(handle)
    if reader.fieldnames != TRACE_HEADER:
      fail(f"trace schema is {reader.fieldnames!r}, expected {TRACE_HEADER!r}")
    rows = list(reader)
  if not rows or len(rows) % 4:
    fail("trace must contain a positive multiple of four rows")
  draws = len(rows) // 4
  for index, row in enumerate(rows):
    chain = integer(row["chain"], "chain")
    sweep = integer(row["sweep"], "sweep")
    expected_chain = index // draws + 1
    expected_sweep = integer(rows[0]["sweep"], "first sweep") + index % draws
    if chain != expected_chain or sweep != expected_sweep:
      fail(("trace key order", index, chain, sweep, expected_chain, expected_sweep).__repr__())
    for variable in VARIABLES:
      try:
        value = float(row[variable])
      except ValueError as error:
        fail(f"trace {variable} is not numeric at row {index + 1}: {error}")
      if not math.isfinite(value):
        fail(f"trace {variable} is nonfinite at row {index + 1}")
  return rows


def close(actual: float, expected: float, label: str) -> float:
  if not math.isfinite(actual) or not math.isfinite(expected):
    fail((label, actual, expected).__repr__())
  difference = abs(actual - expected)
  scale = max(abs(expected), 1.0)
  bound = max(1e-9, scale * 1e-8)
  if difference > bound:
    fail((label, actual, expected, difference, bound).__repr__())
  return difference / scale


def optional_float(value: str | float | int | None, label: str) -> float | None:
  if value is None or value == "":
    return None
  try:
    result = float(value)
  except (TypeError, ValueError) as error:
    fail(f"{label} is not numeric: {error}")
  if not math.isfinite(result):
    fail(f"{label} is nonfinite")
  return result


def find_diagnostics(value: object) -> dict[str, object] | None:
  if isinstance(value, dict):
    diagnostics = value.get("diagnostics")
    if isinstance(diagnostics, dict) and {"chains", "draws_per_chain", "variables", "metrics"}.issubset(diagnostics):
      return diagnostics
    if {"chains", "draws_per_chain", "variables", "metrics"}.issubset(value):
      return value
    for child in value.values():
      found = find_diagnostics(child)
      if found is not None:
        return found
  elif isinstance(value, list):
    for child in value:
      found = find_diagnostics(child)
      if found is not None:
        return found
  return None


def read_diagnostics_json(work: Path, explicit: Path | None) -> dict[str, object]:
  paths = [explicit] if explicit is not None else []
  if explicit is None:
    paths.extend([work / "generation.jsonl", work / "diagnostics.jsonl", work / "out.jsonl"])
    paths.extend(sorted(work.glob("*.jsonl")))
  seen: set[Path] = set()
  for path in paths:
    if path is None or path in seen or not path.is_file():
      continue
    seen.add(path)
    for line_number, line in enumerate(path.read_text().splitlines(), 1):
      try:
        event = json.loads(line)
      except json.JSONDecodeError as error:
        fail(f"invalid JSON in {path}:{line_number}: {error}")
      diagnostics = find_diagnostics(event)
      if diagnostics is not None:
        return diagnostics
  fail("could not find Gaussian diagnostics in JSONL output")


def check_dataset_metadata(diagnostics: dict[str, object], row_count: int) -> None:
  if diagnostics.get("chains") != 4 or diagnostics.get("draws_per_chain") != row_count // 4:
    fail(("diagnostics dimensions", diagnostics.get("chains"), diagnostics.get("draws_per_chain"), row_count).__repr__())
  if diagnostics.get("parameter_names") != VARIABLES:
    fail(f"diagnostic parameter order differs from the trace: {diagnostics.get('parameter_names')}")
  variables = diagnostics.get("variables")
  if not isinstance(variables, list) or len(variables) != 3 or len(set(variables)) != 3:
    fail(f"expected the three source variables in command order: {variables}")
  trace = diagnostics.get("trace")
  if isinstance(trace, dict):
    columns = trace.get("columns")
    if isinstance(columns, list):
      names = [column.get("name") if isinstance(column, dict) else column for column in columns]
      if names != TRACE_HEADER:
        fail(("diagnostic trace columns", names, TRACE_HEADER).__repr__())
    if trace.get("row_count") is not None and trace.get("row_count") != row_count:
      fail(("diagnostic trace row_count", trace.get("row_count"), row_count).__repr__())
    if trace.get("path") is not None and Path(str(trace["path"])).name not in {"chain_trace", "chain_trace.csv"}:
      fail(("diagnostic trace path", trace.get("path")).__repr__())


def compare_metrics(diagnostics: dict[str, object], oracle: list[dict[str, str]]) -> tuple[int, float]:
  if len(oracle) != len(VARIABLES):
    fail(("R oracle row count", len(oracle), len(VARIABLES)).__repr__())
  if [row.get("parameter") for row in oracle] != VARIABLES:
    fail(("R oracle parameter order", [row.get("parameter") for row in oracle]).__repr__())
  metrics = diagnostics.get("metrics")
  if not isinstance(metrics, list) or len(metrics) != len(VARIABLES):
    fail(("JSON metrics", metrics).__repr__())
  maximum = 0.0
  compared = 0
  for index, (actual, expected) in enumerate(zip(metrics, oracle, strict=True)):
    if not isinstance(actual, dict):
      fail(("JSON metric row", index, actual).__repr__())
    name = actual.get("parameter", actual.get("variable", actual.get("name")))
    if name is not None and name != VARIABLES[index]:
      fail(("JSON metric name", index, name, VARIABLES[index]).__repr__())
    for field in METRIC_FIELDS:
      native = optional_float(actual.get(field), f"JSON {index} {field}")
      reference = optional_float(expected.get(field), f"R {index} {field}")
      if native is None or reference is None:
        if native is not None or reference is not None:
          fail(("undefined metric mismatch", index, field, native, reference).__repr__())
      else:
        maximum = max(maximum, close(native, reference, (index, field).__repr__()))
        compared += 1
  return compared, maximum


def run_one(work: Path, r_script: Path, r_lib: Path | None, json_path: Path | None) -> None:
  trace_path = work / "chain_trace.csv"
  if not trace_path.is_file():
    fail(f"missing native trace: {trace_path}")
  trace = read_trace(trace_path)
  diagnostics = read_diagnostics_json(work, json_path)
  check_dataset_metadata(diagnostics, len(trace))
  with tempfile.TemporaryDirectory(prefix="tabdat-diagnostics-") as temporary:
    oracle_path = Path(temporary) / "oracle.csv"
    environment = os.environ.copy()
    if r_lib is not None:
      environment["R_LIBS"] = str(r_lib)
    subprocess.run(
      ["Rscript", "--vanilla", str(r_script), str(trace_path), str(oracle_path)],
      check=True,
      env=environment,
    )
    with oracle_path.open(newline="") as handle:
      oracle_reader = csv.DictReader(handle)
      if oracle_reader.fieldnames != ["parameter", *METRIC_FIELDS]:
        fail(("R oracle schema", oracle_reader.fieldnames).__repr__())
      oracle = list(oracle_reader)
  compared, maximum = compare_metrics(diagnostics, oracle)
  print(f"{work}: trace {len(trace)} rows, metrics {compared} defined, max scaled error {maximum:.3g}")


def verify_source_hashes(source_dir: Path) -> dict[str, tuple[str, int, int, int | None]]:
  module_path = Path(__file__).with_name("verify_cases.py")
  specification = importlib.util.spec_from_file_location("verify_cases", module_path)
  if specification is None or specification.loader is None:
    fail(f"cannot import source-case ledger: {module_path}")
  module = importlib.util.module_from_spec(specification)
  specification.loader.exec_module(module)
  cases = module.CASES
  for case, (digest, _missing, _both, _events) in cases.items():
    source = source_dir / f"mma27{case}.asc"
    if not source.is_file():
      fail(f"missing source case: {source}")
    actual = hashlib.sha256(source.read_bytes()).hexdigest()
    if actual != digest:
      fail(("source SHA-256 mismatch", case, actual, digest).__repr__())
  return cases


def main() -> None:
  parser = argparse.ArgumentParser(description=__doc__)
  parser.add_argument("work", type=Path, nargs="?", help="one native diagnostics output directory")
  parser.add_argument("--r-script", type=Path, default=Path(__file__).with_name("diagnostic_reference.R"))
  parser.add_argument("--r-lib", type=Path, help="R library containing posterior 1.8.1")
  parser.add_argument("--json", type=Path, help="explicit JSONL file for one work directory")
  parser.add_argument("--cases-root", type=Path, help="root containing all eight case output directories")
  parser.add_argument("--source-dir", type=Path, help="directory containing pinned mma27*.asc source files")
  parser.add_argument("--baseline-dir", type=Path, help="optional case root with original completed/estimates exports")
  args = parser.parse_args()
  if args.cases_root is None and args.work is None:
    parser.error("provide WORK or --cases-root")
  if args.cases_root is not None:
    if args.source_dir is None:
      parser.error("--cases-root requires --source-dir")
    cases = verify_source_hashes(args.source_dir)
    for case in cases:
      case_work = args.cases_root / case
      run_one(case_work, args.r_script, args.r_lib, None)
      if args.baseline_dir is not None:
        for name in ("completed.csv", "estimates.csv"):
          actual = case_work / name
          expected = args.baseline_dir / case / name
          if not actual.is_file() or not expected.is_file():
            fail(("baseline export missing", case, name).__repr__())
          if actual.read_bytes() != expected.read_bytes():
            fail(("baseline export changed", case, name).__repr__())
    print(f"verified {len(cases)} pinned source cases")
  else:
    run_one(args.work, args.r_script, args.r_lib, args.json)


if __name__ == "__main__":
  main()
