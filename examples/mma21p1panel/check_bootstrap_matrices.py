#!/usr/bin/env python3
"""Independent validation of C21-P1-REPORT on original MOM and its historical log."""
import csv
from decimal import Decimal
import hashlib
import json
import math
from pathlib import Path
import re
import statistics
import struct
import sys

from check_comparisons import LOG, SOURCE
from check_fe_level_bootstrap import audit as check_fe
from check_random_effects_gls_refit_bootstrap import audit as check_gls, rows
from check_random_effects_ml_bootstrap import audit as check_ml

NAMES = ["polsbootse", "bebootse", "febootse", "fdiffbootse", "reglsbootse", "remlebootse"]
HEADER = ["matrix_name", "slope_se", "intercept_se", "slope_name", "people_per_draw", "replications"]


def close(a, b):
  assert abs(float(a)-float(b)) < 1e-10, (a, b)


def between_single(raw):
  tokens = raw.read_bytes().split()
  def means(column):
    values = [struct.unpack("<f", struct.pack("<f", float(v)))[0] for v in tokens[column::8]]
    return [statistics.fmean(values[i:i+10]) for i in range(0,5320,10)]
  return statistics.linear_regression(means(1), means(0)).slope


def historical(log, original, single):
  # Verify the saved matrices against the detailed bootstrap sections at
  # both printed precisions, independently of the native random stream.
  values = re.findall(r"^(\w+)\[1,2\]\n +_bs_1 +_bs_2\nse +(\S+) +(\S+) *$", log, re.M)
  assert [name for name, _, _ in values] == NAMES
  reported = re.findall(r"^ +_bs_([12]) +\| +500 +(\S+) +\S+ +(\S+) +.*\(N\) *$", log, re.M)

  def bounds(token):
    x = Decimal(token)
    half = Decimal(5).scaleb(x.as_tuple().exponent-1)
    return x-half, x+half

  mismatched = []
  for i, (value, fit) in enumerate(zip(values, original, strict=True)):
    assert fit["matrix_name"] == value[0] and fit["replicate"] == "0"
    for j, k in enumerate(("slope", "intercept")):
      index, estimate, se = reported[2*i+j]
      assert int(index) == j+1
      lo, hi = bounds(estimate)
      if not lo <= Decimal(fit[k]) <= hi:
        mismatched.append((fit["matrix_name"],k))
        assert lo <= Decimal(str(single)) <= hi
      left, right = bounds(se)
      lower, upper = bounds(value[j+1])
      assert 0 < max(left, lower) <= min(right, upper)
  assert len(reported) == 12 and mismatched == [("bebootse","slope")]
  return {name:(float(b),float(a)) for name,b,a in values}


def check_refits(refits, paired):
  expected_keys = ["replicate","people","seq","matrix_name","slope","intercept"]
  assert len(refits) == len(paired)-6 == 3000
  series = {key:([],[]) for key in NAMES}
  for i, (row, ref) in enumerate(zip(refits,paired[6:],strict=True)):
    rep, index = divmod(i, 6)
    assert list(row) == expected_keys
    assert row["replicate"] == ref["replicate"] == str(rep+1)
    assert row["seq"] == str(index+1) and row["people"] == "532"
    name = NAMES[index]
    assert row["matrix_name"] == ref["matrix_name"] == name
    for j,k in enumerate(("slope","intercept")):
      close(row[k],ref[k])
      series[name][j].append(float(ref[k]))
  return {k:tuple(statistics.stdev(col) for col in pair) for k,pair in series.items()}


def check_outputs(events, display, exported, expected):
  assert all(e["schema_version"] == 1 and "error" not in e for e in events)
  tables = [e["data"] for e in events if e["result_type"] == "TableResult"]
  assert tables[-2]["headers"] == ["fits"] and tables[-2]["rows"] == [[3000]]
  assert tables[-1]["headers"] == HEADER
  tail = display.split("\t".join(HEADER)+"\n")
  assert len(tail) == 2
  terminal = list(csv.reader(tail[1].split("(6 rows shown)",1)[0].splitlines(),delimiter="\t"))
  assert list(exported[0]) == HEADER
  for data in [tables[-1]["rows"],terminal,[list(row.values()) for row in exported]]:
    for i,(name,row) in enumerate(zip(NAMES,data,strict=True)):
      assert len(row)==6 and row[0]==name and row[3]==("dlnwg" if i==3 else "lnwg")
      assert list(map(str,row[4:]))==["532","500"]
      for value,target in zip(row[1:3],expected[name],strict=True):
        close(value,target)


def check_probe(probe, paired, saved, expected, counts):
  assert len(probe)==501
  assert [int(row["people"]) for row in probe] == [532]+counts
  for i, label in [(1,"be"), (4,"gls"), (5,"ml")]:
    name = NAMES[i]
    for j,k in enumerate(("slope","intercept")):
      field = label + ("_b" if j==0 else "_a")
      assert abs(float(probe[0][field])-float(paired[i][k])) < 1e-7
      values = [float(row[field]) for row in probe[1:]]
      assert all(map(math.isfinite, values))
      spread = statistics.stdev(values)
      historical_se = saved[name][j]
      assert abs(spread-historical_se)<abs(expected[name][j]-historical_se)
      print(f"{name} {k}  independent {expected[name][j]:.8f}  merged {spread:.8f}  printed {historical_se:.8f}")


def main(source, ref, native, text):
  raw = source/"MOM.dat"
  log = source/"mma21p1panfeandre.txt"
  assert hashlib.sha256(raw.read_bytes()).hexdigest()==SOURCE
  assert hashlib.sha256(log.read_bytes()).hexdigest()==LOG
  paths = sorted(native.glob("panel_*.csv"))
  assert len(paths)==11
  for path in paths:
    with path.open("rb") as a, (text/path.name).open("rb") as b:
      assert hashlib.file_digest(a,"sha256").digest()==hashlib.file_digest(b,"sha256").digest()
  for key, check in [("fe",check_fe), ("gls",check_gls), ("ml",check_ml)]:
    check(native,ref/key,raw)
  with (ref/"gls/draws.csv").open() as f:
    draws = list(csv.DictReader(f))
    counts = [len({row["index0"] for row in draws[i:i+532]}) for i in range(0,len(draws),532)]
  paired = rows(ref/"paired.csv")
  saved = historical(log.read_text(), paired[:6], between_single(raw))
  expected = check_refits(rows(native/"panel_bootstrap_refits.csv"),paired)
  events = list(map(json.loads,(native/"result").read_text().splitlines()))
  check_outputs(events,(text/"result").read_text(),rows(native/"panel_bootstrap_matrices.csv"),expected)
  check_probe(rows(ref/"merged_diagnostic.csv"),paired,saved,expected,counts)
  print("3,000 paired fits, all 12 SEs, historical rounding windows and 11 identical CSVs verified")


if __name__ == "__main__":
  if len(sys.argv)!=5:
    raise SystemExit("usage: check_bootstrap_matrices.py source R_reference json_dir text_dir")
  main(*map(Path,sys.argv[1:]))
