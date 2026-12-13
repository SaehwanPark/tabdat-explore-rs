"""Audit variable-wise samples and the two distributions in MMA §24.7."""
from decimal import Decimal
import hashlib
import json
import math
from pathlib import Path
import re
import sys

from check_individual_descriptives import audit_source
from check_reference import rows

FILES = ("log_quantiles.csv", "log_moments.csv", "log_extremes.csv", "visit_frequencies.csv")
EXACT = {"percentile", "n", "sum_weights", "tail_rank", "low_row", "high_row",
         "pharvis", "frequency", "cumulative", "smallest", "largest"}
LOG_SHA = "b86983173c9c712d10df522a0d3ce566fd7c03b77d9f9739b9e776c44223d33e"


def check(value, reference, field):
  if reference == "":
    assert value in (None, ""), (field, value)
  elif field in EXACT:
    assert float(value) == float(reference), (field, value, reference)
  else:
    assert math.isfinite(float(value)) and abs(float(value)-float(reference)) <= 1e-10, (
      field, value, reference)


def historical(log, tables, detail):
  raw = log.read_bytes()
  assert hashlib.sha256(raw).hexdigest() == LOG_SHA
  text = raw.decode("latin1")
  quantiles, moments, extremes, visits = tables
  printed = 0

  def match(value, token):
    nonlocal printed
    target = Decimal(token.replace(",", ""))
    half = Decimal("0.5").scaleb(target.as_tuple().exponent)
    assert abs(Decimal(str(value))-target) <= half, (value, token)
    printed += 1

  if detail:
    section = text.split(". sum LNHHEXP, detail")[1].split(". tabulate PHARVIS")[0]
    parts = [line.split() for line in section.splitlines() if "%" in line]
    assert len(parts) == len(quantiles) == 9
    for row, tokens in zip(quantiles, parts, strict=True):
      assert row["percentile"]+"%" == tokens[0]
      match(row["type2"], tokens[1])
    for i, row in enumerate(extremes):
      match(row["smallest"], parts[i][2])
      match(row["largest"], parts[-1-i][2])
    for key, name in zip(moments[0], ("Obs", "Sum of Wgt.", "Mean", "Std. Dev.",
                                     "Variance", "Skewness", "Kurtosis"), strict=True):
      match(moments[0][key], section.split(name)[1].split()[0])
    assert printed == 24

  section = text.split(". tabulate PHARVIS")[1].split(". hist PHARVIS")[0]
  facts = re.findall(r"^\s*(\d+)\s*\|\s*([\d,]+)\s+([\d.]+)\s+([\d.]+)\s*$", section, re.M)
  assert len(visits) == len(facts) == 22
  for row, tokens in zip(visits, facts, strict=True):
    for key, token in zip(("pharvis", "frequency", "percent", "cumulative_percent"),
                          tokens, strict=True):
      match(row[key], token)
  total = section.split("Total |")[1].split()
  match(visits[-1]["n"], total[0])
  match(visits[-1]["cumulative_percent"], total[1])
  assert printed == (114 if detail else 90)
  return printed


def audit(work, reference, raw, mode, log):
  source = audit_source(work, reference, raw, mode)
  records = [json.loads(line) for line in (work/"result.jsonl").read_text().splitlines()]
  assert all(e["schema_version"] == 1 and "error" not in e for e in records)

  def select(name):
    return [r["data"] for r in records if r["result_type"] == name]

  preflight, = select("TableResult")
  members = rows(reference/"members.csv")
  sizes = [len(source)]
  for key in ("lnhhexp", "pharvis"):
    ids = [row["source_row"] for row in source if row[key] != ""]
    assert ids == [m["source_row"] for m in members if m["variable"] == key]
    sizes.append(len(ids))
  assert preflight["rows"] == [sizes]
  if mode in ("--ascii", "--dta"):
    assert sizes == [27766, 27765, 27765]
  assert records[-1]["result_type"] == "ActivateResult"
  final = records[-1]["data"]
  assert final["table_name"] == "distribution_source" and final["dataset"]["row_count"] == sizes[0]
  assert [c["name"] for c in final["dataset"]["columns"]] == ["source_row", "lnhhexp", "pharvis"]
  tables = []
  checked = 0
  for file, preview, export in zip(FILES, select("PreviewResult"), select("ExportResult"), strict=True):
    table = rows(work/file)
    targets = rows(reference/file)
    assert export["path"] == export["dataset"]["path"] == file
    assert [c["name"] for c in export["dataset"]["columns"]] == preview["columns"]
    assert export["dataset"]["row_count"] == len(table) == len(targets)
    assert len(preview["rows"]) == min(len(table), 31)
    for i, (record, target) in enumerate(zip(table, targets, strict=True)):
      assert list(record) == list(target) == preview["columns"]
      for j, (key, expected) in enumerate(target.items()):
        check(record[key], expected, key)
        if i < 31:
          check(preview["rows"][i][j], expected, key)
        checked += 1
    tables.append(table)
  detail, = select("SummarizeDetailResult")
  assert detail["quantile_method"] == "linear_type_7"
  summary, = detail["rows"]
  for native, row in zip(summary["percentiles"], tables[0], strict=True):
    check(native["percentile"], row["percentile"], "percentile")
    check(native["value"], row["type7"], "type7")
  assert summary["summary"]["variable"] == "lnhhexp"
  for key, field in (("minimum", "smallest"), ("maximum", "largest")):
    check(summary["summary"][key], tables[2][0][field], field)
  assert summary["summary"]["count"] == sizes[1]
  for key in ("mean", "std_dev"):
    check(summary["summary"][key], tables[1][0][key], key)
  visits, = select("TabulateResult")
  assert visits["headers"] == ["pharvis", "Count", "Percent"]
  for native, row in zip(visits["rows"], tables[3], strict=True):
    for value, key in zip(native, ("pharvis", "frequency", "percent"), strict=True):
      check(value, row[key], key)
  printed = historical(log, tables, mode == "--dta") if log else 0
  return sizes, checked, printed


if __name__ == "__main__":
  if not __debug__ or len(sys.argv) not in (5, 6):
    raise SystemExit("usage: check_individual_distributions.py work reference raw --ascii|--dta|--csv [log]")
  log = Path(sys.argv[5]) if len(sys.argv) == 6 else None
  sizes, checked, printed = audit(*map(Path, sys.argv[1:4]), sys.argv[4], log)
  print(sys.argv[4], sizes, checked, "R export cells and", printed, "author cells verified")
