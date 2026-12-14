#!/usr/bin/env python3
"""Audit the original DTA two-part diagnostics in fresh JSON and text runs."""
from pathlib import Path
import hashlib
import json
import math
import re
import subprocess
import sys
import tempfile

import check_twopart as part
from check_reports import printed

HERE = Path(__file__).resolve().parent
OUTPUT = "rand_residuals.csv"
N, POSITIVE = part.N, part.POSITIVE
AUTO_HASH = "32254db8bef87c718d787dc77e9450bc54d743dfc70da78e9f92df489aa86fd1"


def check_tests(d,rows,ref):
  positive = [i for i,r in enumerate(rows) if float(r["MED"])>0]
  assert len(positive)==POSITIVE
  assert d[5]==d[19] and d[19]["df_residual"]==4263
  assert len(rows)==N and all(len(r)==33 for r in rows)
  for r in rows:
    assert r["part_residual"]==r["refit_residual"]
    assert (r["rLNMED"]=="")== (r["part_residual"]=="")== (float(r["MED"])==0)
  for i,r in zip(positive,ref("residuals"),strict=True):
    assert int(r["source_row"])==i+1
    part.near(rows[i]["refit_residual"],r["residual"],1e-11,0)
    part.near(rows[i]["rLNMED"],r["rLNMED"],2e-14,0)

  for i,r in zip((20,22,23,24,25,26),ref("variance"),strict=True):
    t = d[i]
    rhs = r["rhs"]=="TRUE"
    assert t["rhs"]==rhs and t["outcome"]=="LNMED" and t["method"]==r["method"]
    assert t["directions"]==(part.TERMS if rhs else ["fitted"])
    assert t["sample"]=={"total_observations":N,"dropped_observations":N-POSITIVE,
                         "retained_indices":positive,"weights":None,"cluster_groups":None}
    assert t["observation_count"]==int(r["observation_count"])==POSITIVE
    assert t["df_numerator"]==int(r["df_numerator"])
    assert t["df_denominator"]==(int(r["df_denominator"]) if r["df_denominator"] else None)
    for field in ("statistic","explained_sum_squares","auxiliary_r_squared"):
      part.near(t[field],r[field],1e-13,1e-11)
    part.near(t["p_value"],r["p_value"],0,5e-10)

  gold = {r["variable"]:r for r in ref("normality")}
  for i,names in [(21,["LNMED","rLNMED"]),(27,["LNMED","rLNMED"]),(28,["MED","part_residual"])]:
    t = d[i]
    assert t["adjusted"]==(i!=27) and t["degrees_of_freedom"]==2
    assert t["total_rows"]==N and t["eligible_rows"]==(POSITIVE if i==28 else N)
    for a,name in zip(t["rows"],names,strict=True):
      r = dict(gold[name])
      assert a["variable"]==name and a["observation_count"]==POSITIVE
      assert a["excluded_incomplete"]==t["eligible_rows"]-POSITIVE
      if i==27:
        r["chi_squared"] = r["raw_chi_squared"]
        r["log_p_value"] = -float(r["chi_squared"])/2
        r["p_value"] = math.exp(r["log_p_value"])
      for k in ("skewness","kurtosis","skewness_z","kurtosis_z","raw_chi_squared","chi_squared","log_p_value"):
        part.near(a[k],r[k],1e-12,1e-11)
      for k in ("skewness_p","kurtosis_p","p_value"):
        part.near(a[k],r[k],0,5e-10)
  assert d[28]["rows"][0]["log_p_value"] < -4000 and d[28]["rows"][0]["p_value"]==0


def check_summaries(d,ref):
  for tag,rows in [("summary",d[15]["rows"]),("positive",[r["summary"] for r in d[16]["rows"]])]:
    for row,r in zip(rows,ref(tag),strict=True):
      assert row["variable"]==r["variable"] and row["count"]==int(r["count"])
      for k in part.FIELDS:
        part.near(row[k],r[k],1e-12,1e-13)
  assert d[16]["quantile_method"]=="linear_type_7"
  quantiles = {(r["summary"]["variable"],p["percentile"]):p["value"]
               for r in d[16]["rows"] for p in r["percentiles"]}
  assert len(quantiles)==18
  fields = ["term","pct","percentile_value","tail_value","variance","skewness","kurtosis"]
  assert d[17]["headers"]==fields
  for row,r in zip(d[17]["rows"],ref("detail"),strict=True):
    assert row[:2]==[r["term"],int(r["pct"])]
    part.near(quantiles[tuple(row[:2])],r["type7"],1e-12,2e-13)
    for k,x in zip(fields[2:],row[2:],strict=True):
      if r[k]:
        part.near(x,r[k],1e-12,2e-13)
      else:
        assert x is None


def check_log(log,d):
  checks = []
  fields = ["count",*part.FIELDS]
  block = log.split(". sum MED DMED LNMED $XLIST\n")[1].split(". sum MED LNMED if MED>0, detail")[0]
  for row in d[15]["rows"]:
    line, = [l for l in block.splitlines() if l.partition("|")[0].strip()==row["variable"]]
    checks.extend(zip(line.partition("|")[2].split(),[row[k] for k in fields],strict=True))

  details = log.split(". sum MED LNMED if MED>0, detail")[1].split("\n. ")[0]
  by_key = {(r[0],r[1]):r[2:] for r in d[17]["rows"]}
  for printed_table,r in zip(details.split("Percentiles      Smallest")[1:],d[16]["rows"],strict=True):
    summary = r["summary"]
    name = summary["variable"]
    lines = [l.split() for l in printed_table.splitlines() if re.match(r"^\s*\d+%",l)]
    assert len(lines)==9
    for tokens in lines:
      pct = int(tokens[0][:-1])
      x,tail,*moments = by_key[name,pct]
      checks.append((tokens[1],x))
      if pct!=50:
        checks.append((tokens[2],tail))
    for label,x in zip(["Obs","Sum of Wgt.","Mean","Std. Dev.","Variance","Skewness","Kurtosis"],
                       [summary["count"],summary["count"],summary["mean"],summary["std_dev"],
                        *by_key[name,50][2:]],strict=True):
      token, = [l.split()[-1] for l in printed_table.splitlines() if label in l]
      checks.append((token,x))
  assert len(checks)==148
  bp = log.split(". hettest\n")[1].split("\n. ")[0]
  for field,k in [("chi2(1)","statistic"),("Prob > chi2","p_value")]:
    token, = [l.split()[-1] for l in bp.splitlines() if field in l]
    checks.append((token,d[20][k]))
  tests = log.split(". sktest LNMED rLNMED\n")[1].split("\n. ")[0]
  for r in d[21]["rows"]:
    line, = [l for l in tests.splitlines() if l.partition("|")[0].strip()==r["variable"]]
    skew,kurt,statistic,p = line.partition("|")[2].split()
    assert statistic=="." and math.isfinite(r["chi_squared"])
    checks.extend([(skew,r["skewness_p"]),(kurt,r["kurtosis_p"]),(p,r["p_value"])])
  ll = re.findall(r"^lltwopart =\s*(\S+)",log,re.M)
  assert len(ll)==2 and ll[0]==ll[1]
  checks.append((ll[0],d[2]["log_likelihood"]+d[19]["log_likelihood"]))
  differences = [(token,value) for token,value in checks if not printed(value,token)]
  assert len(checks)==157 and not differences, differences


def check_auto(work,binary,data):
  # Independent printed examples in [R] sktest and regress postestimation.
  assert hashlib.sha256(data.read_bytes()).hexdigest()==AUTO_HASH
  raw = subprocess.check_output(
    [binary,"--json","-c",f'use "{data}"',"-c","sktest mpg trunk",
     "-c","regress price weight i.foreign##c.mpg","-c","estat hettest"],cwd=work,text=True)
  load,sk,ols,bp = [json.loads(line)["data"] for line in raw.splitlines()]
  assert load["dataset"]["row_count"]==ols["observation_count"]==74
  assert sk["adjusted"] and bp["directions"]==["fitted"] and bp["df_numerator"]==1
  for r,tokens in zip(sk["rows"],[
    ("mpg","0.0015","0.0804","10.95","0.0042"),
    ("trunk","0.9115","0.0445","4.19","0.1228"),
  ],strict=True):
    assert r["variable"]==tokens[0] and r["observation_count"]==74
    for k,t in zip(["skewness_p","kurtosis_p","chi_squared","p_value"],tokens[1:],strict=True):
      assert printed(r[k],t)
  assert printed(bp["statistic"],"6.50") and printed(bp["p_value"],"0.0108")


def main(binary,source,auto=None):
  with tempfile.TemporaryDirectory() as directory:
    work = Path(directory)
    gates = part.prepare(work,source)
    subprocess.run(["Rscript","--vanilla",HERE/"reference_residuals.R","full.asc","reference"],
                   cwd=work,check=True)
    events,screen,rows = part.run(work,binary,"residuals.td",OUTPUT)
    assert [e["result_type"] for e in events[15:]]==[
      "SummarizeResult","SummarizeDetailResult","TableResult","SqlCreateResult","RegressionResult",
      "HetTestResult","SkTestResult",*(["HetTestResult"]*5),"SkTestResult","SkTestResult",
      "PredictionResult","ExportResult"]
    assert (work/"text"/part.OUTPUT).read_bytes()==(work/"json"/part.OUTPUT).read_bytes()
    d = [e["data"] for e in events]
    part.check_inputs(work,rows)
    part.check_fits(gates,d[2],d[5])
    part.check_points(rows,part.base.read_csv(work/"two_part"/"values.csv"),d[5])

    def ref(name):
      return part.base.read_csv(work/"reference"/(name+".csv"))

    check_tests(d,rows,ref)
    check_summaries(d,ref)
    check_log((work/"mma16p3selection.txt").read_text(),d)
    for token in ("17.108780","13.624220","F(17, 4263)","Royston adjusted","unadjusted",
                  "79.45006","77.88801","log p(joint)"):
      assert token in screen,token
    if auto:
      check_auto(work,binary,auto)
      print("Matched ten printed fields in the independent automobile examples.")
  print("Verified six variance tests, six marginal tests, retained positions and 4,281 residuals.")
  print("Matched all 157 selected printed numbers. Two missing statistics are separate calculations.")


if __name__=="__main__":
  if not __debug__ or len(sys.argv) not in (3,4):
    raise SystemExit("usage: python3 check_residuals.py binary author_folder [auto.dta]")
  main(*(Path(x).resolve() for x in sys.argv[1:]))
