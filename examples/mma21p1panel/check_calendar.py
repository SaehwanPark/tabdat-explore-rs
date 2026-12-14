"""Check calendar.td against the raw MOM keys and the R reference."""
import csv
import json
import math
from pathlib import Path
import sys


def records(path):
  with Path(path).open(newline="") as stream:
    return list(csv.DictReader(stream))


def verify(source,reference):
  events = list(map(json.loads,Path("events").read_text().splitlines()))
  assert all(e["schema_version"]==1 and "error" not in e for e in events)
  reports = {}
  for e in events:
    d = e["data"]
    kind = e["result_type"]
    if kind == "RegressionResult":
      cov = d["covariance"]
      assert d["sample"] == {"total_observations":5320,"dropped_observations":532}
      assert d["covariance_parameter_names"] == ["intercept","lnwg_diff1"]
      reports[cov,"fit"] = d
    elif kind in ("TestResult","LincomResult"):
      reports[cov,"test" if kind=="TestResult" else "lincom"] = d
  assert len(reports)==9
  checked = 0
  for r in records(Path(reference)/"reference.csv"):
    if r["case"]!="fd":
      continue
    cov, section, quantity = (r[k] for k in ["covariance","section","quantity"])
    i, j = int(r["i"]), int(r["j"])
    if section=="coefficient":
      actual = reports[cov,"fit"]["coefficients"][i][quantity]
    elif section=="covariance":
      actual = reports[cov,"fit"]["covariance_matrix"][i][j]
    else:
      actual = reports[cov,section][quantity]
    expected = float(r["value"])
    tol = abs(expected)*1e-8 if quantity=="p_value" else 1e-9
    assert math.isfinite(actual) and abs(actual-expected)<=tol, (r,actual)
    checked += 1
  assert checked==90
  raw = [list(map(float,line.split())) for line in Path(source).read_text().splitlines() if line.strip()]
  actual = records("calendar.csv")
  assert len(actual)==len(raw)==5320
  data = {(r[6],r[7]):(i,r) for i,r in enumerate(raw,1)}
  assert len(data)==5320
  fd = {int(r["source_row"]):r for r in records(Path(reference)/"fd_predictions.csv")}
  assert len(fd)==4788
  errors = []
  missing = 0
  for i,(a,r) in enumerate(zip(actual,raw,strict=True),1):
    h,w,person,year = r[0],r[1],r[6],r[7]
    assert int(a["source_row"])==i and float(a["year"])==year and float(a["id"])==person
    prev = data.get((person,year-1))
    after = data.get((person,year+1))
    third = data.get((person,year-3))
    expected = [
      ("source_row_lag1",prev and prev[0]),("year_lag1",prev and prev[1][7]),
      ("lnhr_lag1",prev and prev[1][0]),("lnwg_lag1",prev and prev[1][1]),
      ("lnhr_diff1",prev and h-prev[1][0]),("lnwg_diff1",prev and w-prev[1][1]),
      ("lnhr_lead1",after and after[1][0]),("lnwg_lead1",after and after[1][1]),
      ("lnwg_diff3",third and w-third[1][1]),
      ("fd_fitted",float(fd[i]["fd_fitted"]) if i in fd else None),
      ("fd_residual",float(fd[i]["fd_residual"]) if i in fd else None),
    ]
    for key,value in expected:
      if value is None:
        assert a[key]=="", (i,key,a[key])
        missing+=1
      else:
        errors.append(abs(float(a[key])-value))
  assert missing==6916 and len(errors)==51604 and max(errors)<1e-9
  print(f"{checked} R cells, {len(errors)} numeric and {missing} NULL cells, max error {max(errors):.4g}")


if __name__=="__main__":
  verify(*sys.argv[1:])
