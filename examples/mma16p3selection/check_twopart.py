#!/usr/bin/env python3
"""Rebuild the full-precision RAND two-part predictions and both panels."""
from pathlib import Path
import hashlib
import json
import math
import shutil
import subprocess
import sys
import tempfile

import check_reference as base
from check_reports import printed

HERE = Path(__file__).resolve().parent
DTA = "randdata.dta"
DTA_HASH = "8364cf9e53e32c794bcf0313a1590adcedf4e0526ba792884c7978cde169a628"
OUTPUT = "rand_two_part.csv"
N, POSITIVE = 5574, 4281
TERMS = base.FIELDS[3:]


def near(actual, expected, absolute=1e-10, relative=1e-12):
  x, y = float(actual), float(expected)
  assert math.isfinite(x) and math.isfinite(y) and abs(x-y) <= absolute + relative*abs(y), (x, y)


def prepare(work, source):
  for name, digest in {**base.SOURCE_HASHES, DTA: DTA_HASH}.items():
    shutil.copyfile(source/name, work/name)
    assert hashlib.sha256((work/name).read_bytes()).hexdigest() == digest, name
  for script, args in [
    ("prepare_dta.R", [DTA, "full.asc", "positions"]),
    ("reference_selection.R", ["full.asc", "quantities.csv", "fitted.csv"]),
    ("reference_twopart.R", ["fitted.csv", "two_part"]),
  ]:
    subprocess.run(["Rscript", "--vanilla", HERE/script, *args], cwd=work, check=True)
  return {(r["quantity"], int(r["i"]), int(r["j"])): float(r["value"])
          for r in base.read_csv(work/"quantities.csv")}


def run(work, binary, script, output):
  for mode in ("text", "json"):
    folder = work/mode
    folder.mkdir()
    shutil.copyfile(work/DTA, folder/DTA)
    with (folder/"events").open("xb") as target:
      subprocess.run([binary, "--"+mode, "-f", HERE/script], cwd=folder, stdout=target, check=True)
  assert (work/"text"/output).read_bytes() == (work/"json"/output).read_bytes()
  events = [json.loads(line) for line in (work/"json"/"events").read_text().splitlines()]
  assert all(e["schema_version"] == 1 and "error" not in e for e in events)
  assert events[-1]["result_type"] == "ExportResult" and events[-1]["data"]["path"] == output
  return events, (work/"text"/"events").read_text(), base.read_csv(work/"json"/output)


def check_inputs(work, actual):
  source_rows = (work/"positions").read_text().splitlines()
  full = (work/"full.asc").read_text().splitlines()
  rounded = (work/"mma16p3selection.asc").read_text().split()
  assert len(actual) == len(source_rows) == len(full) == N
  assert len(rounded) == N * len(base.FIELDS)
  errors = {name: 0 for name in base.FIELDS}
  for i, (r, position, values) in enumerate(zip(actual, source_rows, full, strict=True)):
    assert int(r["source_row"]) == i+1 and r["source_position"] == position
    for j, (name, value) in enumerate(zip(base.FIELDS, values.split(), strict=True)):
      short = rounded[i*len(base.FIELDS)+j]
      assert (value == ".") == (short == ".") == (r[name] == "")
      if value != ".":
        # The native route keeps the original binary values, even when
        # the authors' separate printed export has fewer digits.
        assert float(r[name]) == float(value), (i, name)
        errors[name] = max(errors[name], abs(float(short)-float(value)))
  assert errors["DMED"] == 0 and errors["MED"] < 0.00438
  assert max(e for k,e in errors.items() if k != "MED") < 5e-6
  assert sum(float(r["DMED"]) for r in actual) == POSITIVE


def check_fits(gates, probit, ols):
  assert probit["event_count"] == POSITIVE
  assert probit["sample"]["retained_indices"] == list(range(N))
  assert ols["df_residual"] == POSITIVE - 18
  assert ols["sample"]["dropped_observations"] == N - POSITIVE
  for fit, prefix, count, y in [(probit,"probit",N,"DMED"), (ols,"twopart_ols",POSITIVE,"LNMED")]:
    assert fit["predictors"] == TERMS and fit["outcome"] == y
    assert fit["observation_count"] == count
    assert [b["name"] for b in fit["coefficients"]] == ["intercept", *TERMS]
    base.compare_vector(fit["coefficients"], gates, prefix+"_value", prefix+"_standard_error")
    base.compare_matrix(fit["covariance_matrix"], gates, prefix+"_covariance", 18, 1e-8)
    near(fit["log_likelihood"], base.quantity(gates, prefix+"_loglikelihood"), 1e-8)


def check_points(rows, reference, ols):
  for native, gold in zip(rows, reference, strict=True):
    assert native["source_row"] == gold["source_row"]
    for key in ("pLNMED", "probsel2part", "ols_variance", "pMEDpos2part", "pMEDall2part",
                "xbprobit", "part_probability", "part_log_mean"):
      near(native[key], gold[key], 1e-10, 1e-14)
    near(native["ols_variance"], ols["root_mse"]**2)
    assert (native["part_residual"] == "") == (gold["part_residual"] == "") == (gold["LNMED"] == "")
    if gold["part_residual"]:
      near(native["part_residual"], gold["part_residual"])


def check_matrix(result, names, reference, count, covariance=False):
  assert result["variables"] == names and result["covariance"] is covariance
  assert result["total_rows"] == N and result["eligible_rows"] == result["observation_count"] == count
  assert result["degrees_of_freedom"] == count-1 and result["excluded_incomplete"] == 0
  matrix = result["matrix"]
  assert len(matrix) == len(names) == len(reference)
  for i, row in enumerate(reference):
    assert row[""] == names[i] and list(row)[1:] == names
    assert len(matrix[i]) == len(names)
    for j, name in enumerate(names):
      assert matrix[i][j] == matrix[j][i]
      near(matrix[i][j], row[name], 1e-12, 1e-12)


FIELDS = ["mean", "std_dev", "minimum", "maximum"]


def check_summary(result, names, reference, count):
  rows = result["rows"]
  assert [r["variable"] for r in rows] == names
  for row, gold in zip(rows, reference, strict=True):
    assert row["count"] == count and row["variable"] == gold[""]
    for key, target in zip(FIELDS, ["mean", "sd", "min", "max"], strict=True):
      near(row[key], gold[target])


def source_panel(log, command, names, count, result, condition="", occurrence=0):
  header = ". " + command + " " + " ".join(names) + condition
  lines = log.splitlines()
  start = [i for i,l in enumerate(lines) if l.strip() == header][occurrence]
  lines = lines[start+1:]
  stop = next(i for i,l in enumerate(lines) if l.startswith("."))
  block = lines[:stop]
  if command == "corr":
    assert f"(obs={count})" in block
  checks = []
  for i, name in enumerate(names):
    line, = [l for l in block if l.partition("|")[0].strip() == name]
    tokens = line.partition("|")[2].split()
    if command == "corr":
      expected = result["matrix"][i][:i+1]
    else:
      row = result["rows"][i]
      assert row["count"] == count and row["variable"] == name
      expected = [row[k] for k in ["count", *FIELDS]]
    checks.extend((name,j,token,value) for j,(token,value) in
                  enumerate(zip(tokens,expected,strict=True)))
  misses = [(name,j,t,x) for name,j,t,x in checks if not printed(x,t)]
  return len(checks), misses


def check_ascii_rounding(work, log):
  # Repeat the R calculation with the separate printed ASCII export.
  # Keep these discrepancies separate from the full DTA acceptance gates.
  subprocess.run(["Rscript", "--vanilla", HERE/"reference_selection.R",
                  "mma16p3selection.asc", "ascii_quantities.csv", "ascii_fitted.csv"],
                 cwd=work, check=True)
  subprocess.run(["Rscript", "--vanilla", HERE/"reference_twopart.R", "ascii_fitted.csv", "ascii"],
                 cwd=work, check=True)
  observed = set()
  for tag,count,condition in [("positive",POSITIVE," if MED > 0"), ("all",N,"")]:
    summary = []
    for row in base.read_csv(work/"ascii"/(tag+"-summary.csv")):
      values = [float(row[k]) for k in ("mean","sd","min","max")]
      summary.append({"variable":row[""], "count":count, **dict(zip(FIELDS,values,strict=True))})
    names = [r["variable"] for r in summary]
    _, differences = source_panel(log,"sum",names,count,{"rows":summary},condition)
    observed.update((tag,name,["count",*FIELDS][j]) for name,j,_,_ in differences)
  assert observed == {
    ("positive","MED","std_dev"), ("positive","pMEDpos2part","maximum"),
    ("all","MED","std_dev"), ("all","pMEDall2part","minimum"),
    ("all","probsel2part","minimum"),
  }, observed


def main(binary, source):
  with tempfile.TemporaryDirectory() as directory:
    work = Path(directory)
    gates = prepare(work, source)
    events, screen, rows = run(work, binary, "twopart.td", OUTPUT)
    assert [e["result_type"] for e in events] == [
      "LoadResult", "SqlCreateResult", "BinaryProbitResult", "PredictionResult", "PredictionResult",
      "RegressionResult", "PredictionResult", "PredictionResult", "SqlCreateResult",
      "SummarizeResult", "CorrelateResult", "SummarizeResult", "CorrelateResult",
      "CorrelateResult", "ExportResult"]
    d = [e["data"] for e in events]
    assert d[0]["dataset"]["row_count"] == 20190 and d[1]["dataset"]["row_count"] == N
    check_inputs(work, rows)
    check_fits(gates, d[2], d[5])
    ref = work/"two_part"
    check_points(rows, base.read_csv(ref/"values.csv"), d[5])
    historical = (work/"mma16p3selection.txt").read_text()
    checks = 0
    for i, tag, count, condition, names in [
      (9,"positive",POSITIVE," if MED > 0",["LNMED","pLNMED","MED","pMEDpos2part"]),
      (11,"all",N,"",["MED","pMEDall2part","DMED","probsel2part"]),
    ]:
      check_summary(d[i], names, base.read_csv(ref/(tag+"-summary.csv")), count)
      check_matrix(d[i+1], names, base.read_csv(ref/(tag+"-cor.csv")), count)
      for j, cmd in enumerate(["sum", "corr"]):
        n, misses = source_panel(historical, cmd, names, count, d[i+j], condition)
        assert not misses, misses
        checks += n
    assert checks == 60
    check_ascii_rounding(work, historical)
    check_matrix(d[13], ["MED","pMEDall2part","DMED","probsel2part"],
                 base.read_csv(ref/"all-cov.csv"), N, covariance=True)
    for text in ("Pearson correlation  N = 4281", "Sample covariance  N = 5574",
                 "0.1669", "0.1772", "0.6380"):
      assert text in screen, text
  print("Verified 5,574 positions in 20,190 rows, 111,480 cells and 4,281 positive outcomes.")
  print("R and native two-part projections, 48 matrix cells and all 60 printed values agree.")


if __name__ == "__main__":
  if len(sys.argv) != 3:
    raise SystemExit("usage: check_twopart.py binary author_folder")
  main(*(Path(p).resolve() for p in sys.argv[1:]))
