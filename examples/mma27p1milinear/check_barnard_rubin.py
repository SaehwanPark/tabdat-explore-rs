#!/usr/bin/env python3
"""Audit finite-complete-data pooling against the independent Base R report."""
import argparse
import csv
import hashlib
import json
import math
from pathlib import Path
import re


LOG_SHA = "0d0633bf3758205423cd909fb20a6b05c6c19ed729eca35e05ad7ce379ef7074"
INPUT_HEADER = ["imputation", "parameter", "estimate", "standard_error", "complete_df"]
REPORT_HEADER = [
  "parameter", "imputations", "complete_df", "estimate", "within_variance",
  "between_variance", "total_variance", "standard_error", "relative_increase",
  "missing_variance_fraction", "observed_df", "degrees_freedom", "statistic",
  "p_value", "confidence_lower", "confidence_upper", "reference",
]
PARAMETERS = ["intercept", "x1missing", "x2missing"]


def rows(path):
  with path.open(newline="") as f:
    return list(csv.DictReader(f))


def check(actual, expected, label, probability=False):
  a = float(actual)
  b = float(expected)
  if not math.isfinite(a) or not math.isfinite(b):
    raise AssertionError((label, a, b))
  difference = abs(a - b)
  scale = max(abs(b), 1.0)
  bound = (abs(b) * 1e-8 if b else 0.0) if probability else max(1e-9, scale * 1e-9)
  if difference > bound:
    raise AssertionError((label, a, b, difference, bound, difference / scale))
  return difference


def integer_text(value, label):
  if not re.fullmatch(r"[0-9]+", value):
    raise AssertionError((label, "not an integer lexical form", value))
  return int(value)


def source_rows(raw):
  blocks = re.split(r"Imputation Number=\s*(\d+)", raw.decode("ascii"))
  if len(blocks) != 21:
    raise AssertionError("author log does not contain ten imputation blocks")
  result = []
  for j in range(1, len(blocks), 2):
    imp = int(blocks[j])
    seen = set()
    for line in blocks[j + 1].splitlines():
      match = re.match(
        r"\s*(Intercept|x1missing|x2missing)\s+1\s+([-\.\d]+)\s+([-\.\d]+)\s+[-\.\d]+\s+\S+\s*$",
        line,
      )
      if not match or match[1] in seen:
        continue
      seen.add(match[1])
      result.append((
        imp,
        "intercept" if match[1] == "Intercept" else match[1],
        float(match[2]),
        float(match[3]),
      ))
      if len(seen) == 3:
        break
    if len(seen) != 3:
      raise AssertionError(("author log block", imp, seen))
  return result


def read_input(path):
  with path.open(newline="") as f:
    reader = csv.DictReader(f)
    if reader.fieldnames != INPUT_HEADER:
      raise AssertionError(("input schema", reader.fieldnames, INPUT_HEADER))
    result = list(reader)
  if not result:
    raise AssertionError("empty estimates.csv")
  groups = {}
  complete_dfs = set()
  for row in result:
    imp = integer_text(row["imputation"], "imputation")
    complete_df = integer_text(row["complete_df"], "complete_df")
    if not 1 <= imp <= 100 or not 1 <= complete_df <= 1000000:
      raise AssertionError(("input bounds", imp, complete_df))
    if row["parameter"] not in PARAMETERS:
      raise AssertionError(("input parameter", row["parameter"]))
    estimate = float(row["estimate"])
    se = float(row["standard_error"])
    if not math.isfinite(estimate) or abs(estimate) > 1e6:
      raise AssertionError(("input estimate", row["estimate"]))
    if not math.isfinite(se) or not 1e-12 <= se <= 1e6:
      raise AssertionError(("input standard_error", row["standard_error"]))
    key = (imp, row["parameter"])
    if key in groups:
      raise AssertionError(("duplicate input key", key))
    groups[key] = (estimate, se)
    complete_dfs.add(complete_df)
  if len(complete_dfs) != 1:
    raise AssertionError(("complete_df must be common", complete_dfs))
  imputation_ids = sorted({key[0] for key in groups})
  if not 2 <= len(imputation_ids) <= 100 or imputation_ids != list(range(1, len(imputation_ids) + 1)):
    raise AssertionError(("imputation grid", imputation_ids))
  if len(result) != 3 * len(imputation_ids):
    raise AssertionError(("input row count", len(result), len(imputation_ids)))
  for parameter in PARAMETERS:
    if sorted(imp for imp, p in groups if p == parameter) != imputation_ids:
      raise AssertionError(("parameter grid", parameter))
  return result, groups, next(iter(complete_dfs)), imputation_ids


def main():
  ap = argparse.ArgumentParser()
  ap.add_argument("native", type=Path)
  ap.add_argument("reference", type=Path)
  mode = ap.add_mutually_exclusive_group(required=True)
  mode.add_argument("--author-log", type=Path)
  mode.add_argument("--synthetic", action="store_true")
  args = ap.parse_args()

  inputs, groups, complete_df, imputation_ids = read_input(args.native / "estimates.csv")
  if args.author_log:
    raw = args.author_log.read_bytes()
    if hashlib.sha256(raw).hexdigest() != LOG_SHA:
      raise AssertionError("author log hash mismatch")
    source = source_rows(raw)
    actual_source = [
      (int(row["imputation"]), row["parameter"], float(row["estimate"]), float(row["standard_error"]))
      for row in inputs
    ]
    if source != actual_source:
      raise AssertionError("author-log estimates/order mismatch")
    if len(source) != 30 or complete_df != 997:
      raise AssertionError(("author-log input", len(source), complete_df))

  events = [json.loads(line) for line in (args.native / "out.jsonl").read_text().splitlines()]
  if not events or any(event.get("schema_version") != 1 or event.get("error") for event in events):
    raise AssertionError("invalid or failed JSON event")
  tables = [event["data"] for event in events if event.get("result_type") == "TableResult"]
  report_tables = [table for table in tables if table.get("headers") == REPORT_HEADER]
  if len(report_tables) != 1:
    raise AssertionError(("JSON report schema", [table.get("headers") for table in tables]))
  report_table = report_tables[0]
  if len(report_table.get("rows", [])) != 3 or any(len(row) != len(REPORT_HEADER) for row in report_table.get("rows", [])):
    raise AssertionError("JSON report row width")
  statuses = [event["data"] for event in events if event.get("result_type") == "StatusResult"]
  if len(statuses) != 1 or statuses[0].get("active_table_name") != "barnard_rubin_marginal_report":
    raise AssertionError("unexpected active table")
  if statuses[0].get("estimation_family") is not None:
    raise AssertionError("pooling must not retain an estimation family")

  actual = rows(args.native / "barnard_rubin_marginal_report.csv")
  reference = rows(args.reference / "barnard_rubin_marginal_report.csv")
  for label, report in (("native", actual), ("reference", reference)):
    if not report or list(report[0]) != REPORT_HEADER:
      raise AssertionError((label, "CSV report schema", list(report[0]) if report else None))
  if len(actual) != 3 or len(reference) != 3 or len(actual) != len(reference):
    raise AssertionError(("report row count", len(actual), len(reference)))

  max_diff = 0.0
  max_scaled = 0.0
  count = 0
  for index, (native_row, reference_row, json_row) in enumerate(
    zip(actual, reference, report_table["rows"])
  ):
    if set(native_row) != set(REPORT_HEADER) or set(reference_row) != set(REPORT_HEADER):
      raise AssertionError(("report fields", index))
    for field in REPORT_HEADER:
      if field in ("parameter", "reference"):
        if native_row[field] != reference_row[field] or json_row[REPORT_HEADER.index(field)] != reference_row[field]:
          raise AssertionError((index, field, native_row[field], reference_row[field], json_row))
      else:
        difference = check(native_row[field], reference_row[field], (index, field), field == "p_value")
        max_diff = max(max_diff, difference)
        max_scaled = max(max_scaled, difference / max(abs(float(reference_row[field])), 1.0))
        check(json_row[REPORT_HEADER.index(field)], reference_row[field], ("json", index, field), field == "p_value")
        count += 1
    if native_row["parameter"] != PARAMETERS[index]:
      raise AssertionError(("report order", index, native_row["parameter"]))

  # Verify all source-derived moments and degrees-of-freedom components that
  # do not depend on the independent implementation of pt/qt.
  for row in actual:
    parameter = row["parameter"]
    entries = [(imp, *groups[(imp, parameter)]) for imp in imputation_ids]
    m = len(entries)
    estimate = math.fsum(entry[1] for entry in entries) / m
    within = math.fsum(entry[2] ** 2 for entry in entries) / m
    between = math.fsum((entry[1] - estimate) ** 2 for entry in entries) / (m - 1)
    total = within + (1 + 1 / m) * between
    relative = (1 + 1 / m) * between / within
    missing = (1 + 1 / m) * between / total
    observed = complete_df * (complete_df + 1) / (complete_df + 3) * within / total
    old_df = math.inf if between == 0 else (m - 1) / missing ** 2
    degrees = observed if between == 0 else 1 / (1 / old_df + 1 / observed)
    expected = {
      "imputations": m, "complete_df": complete_df, "estimate": estimate,
      "within_variance": within, "between_variance": between, "total_variance": total,
      "standard_error": math.sqrt(total), "relative_increase": relative,
      "missing_variance_fraction": missing, "observed_df": observed,
      "degrees_freedom": degrees,
    }
    for field, value in expected.items():
      check(row[field], value, ("source", parameter, field))

  print(f"R: {len(actual)} marginal rows, {count} numeric fields, max abs {max_diff:.3g}, max scaled {max_scaled:.3g}; JSON and CSV match")
  if args.author_log:
    print("author log: 30 ordered displayed per-imputation estimates/SEs and complete_df=997 bound exactly")


if __name__ == "__main__":
  main()
