#!/usr/bin/env python3
"""Check the four fixed-design matrices on the authors' original panel."""
from decimal import Decimal
import hashlib
import json
import math
from pathlib import Path
import re
import subprocess
import sys
import tempfile

from check_comparisons import ROOT
from check_manual_comparisons import (
  DIAGNOSTICS, LOG, PROGRAM, SOURCE, audit as audit_design, read_csv,
)

# The two RE matrices appear in the opposite order in the estimation log.
FITS = {
  "bebootse": ("ave","be_draws",532,200),
  "febootse": ("md","fe_draws",5320,500),
  "remlebootse": ("remled","ml_draws",5320,500),
  "reglsbootse": ("reglsd","gls_draws",5320,500),
}
ORDER = ["bebootse","febootse","reglsbootse","remlebootse"]
COLUMNS = ["replicate","observation_count","coefficient_index","term","estimate"]
HEADER = ["matrix_name","slope_se","intercept_se","slope_name","observations","replications"]
OUTPUTS = ["panel_manual_bootstrap_draws.csv","panel_manual_bootstrap_matrices.csv"]


def close(a,b):
  assert type(a) in (int,float) and math.isclose(a,float(b),rel_tol=0,abs_tol=1e-11),(a,b)


def bounds(token):
  x = Decimal(token)
  half = Decimal(5).scaleb(x.as_tuple().exponent-1)
  return x-half,x+half


def historical(log,summary):
  matrices = re.findall(r"^(\w+)\[1,2\]\n +_bs_1 +_bs_2\nse +(\S+) +(\S+) *$",log,re.M)
  assert [name for name,_,_ in matrices]==list(FITS)
  saved = {name:[a,b] for name,a,b in matrices}
  reported = re.findall(r"^ +_bs_([12]) +\| +(200|500) +(\S+) +\S+ +(\S+) +(\S+) +(\S+) +\(N\) *$",log,re.M)
  assert len(reported)==8
  mismatches = []
  for i,(index,reps,point,se,low,high) in enumerate(reported):
    name = ORDER[i//2]
    assert (int(index),int(reps))==(1+i%2,FITS[name][-1])
    item = summary[name,1-i%2]
    left,right = bounds(point)
    if not left<=Decimal(item["estimate"])<=right:
      mismatches.append((name,index))
      assert left<=Decimal(item["binary32"])<=right
    a,b = bounds(saved[name][i%2])
    c,d = bounds(se)
    s,t = max(a,c),min(b,d)
    assert 0<s<=t
    assert not s<=Decimal(item["standard_error"])<=t
    # R qt(.975, B-1). Only check compatibility of the reported endpoints.
    q = Decimal("1.9719565442517519" if reps=="200" else "1.9647293909876880")
    assert max(left-q*t,bounds(low)[0])<=min(right-q*s,bounds(low)[1])
    assert max(left+q*s,bounds(high)[0])<=min(right+q*t,bounds(high)[1])
  assert mismatches==[("bebootse","1"),("febootse","2"),("reglsbootse","1")]


def check_model(event,name,summary,text):
  prefix,table,n,reps = FITS[name]
  cluster = n==5320
  assert event["result_type"]==("Cluster" if cluster else "")+"BootstrapOlsResult"
  b = event["data"]
  assert b["estimator"]==("cluster" if cluster else "iid")+"_pairs_bootstrap_ols"
  assert b["outcome"]==prefix+"lnhr" and b["predictors"]==[prefix+"lnwg"]
  assert b["seed"]=="10001" and b["rng"]=="xoshiro256++/splitmix64/u64-rejection-v1"
  assert b["sample"]==dict(total_observations=n,dropped_observations=0)
  assert b["observation_count"]==n and b["replications"]==reps and b["include_intercept"]
  assert b["confidence_level"]==95 and b["interval_method"]=="percentile_r_type7"
  if cluster:
    assert b["cluster_order"]=="first_seen_complete_case" and b["cluster_count"]==532
    assert b["cluster_sizes"]==[10]*532 and b["replicate_observation_counts"]==[n]*reps
  meta = b["coefficient_draws"]
  assert meta["table_name"]==table and meta["replicate_base"]==1 and meta["coefficient_index_base"]==0
  d = meta["dataset"]
  assert d["path"]==table and d["row_count"]==2*reps and d["execution_mode"]=="eager"
  assert [v["name"] for v in d["columns"]]==COLUMNS
  assert [v["data_type"] for v in d["columns"]]==["BIGINT"]*3+["VARCHAR","DOUBLE"]
  assert text.count(f"Saved {2*reps} coefficient rows in {table}. Run use {table} to inspect the ordered draws.")==1
  assert b["covariance_parameter_names"]==[c["name"] for c in b["coefficients"]]==["intercept",prefix+"lnwg"]
  assert [len(row) for row in b["covariance_matrix"]]==[2,2]
  assert [r["coefficient_index"] for r in b["estimate_se_ratios"]]==[1,0]
  for j,c in enumerate(b["coefficients"]):
    item = summary[name,j]
    for k in ("estimate","bootstrap_mean","bias","standard_error","ci_lower","ci_upper"):
      close(c[k],item[k])
    for k in range(2):
      close(b["covariance_matrix"][j][k],item[f"cov{k}"])
    ratio = b["estimate_se_ratios"][1-j]
    assert ratio["name"]==c["name"]
    if (name,j)!=("febootse",0):
      close(ratio["ratio"],float(item["estimate"])/float(item["standard_error"]))


def check_tables(events,text,work,ref,summary):
  fits = [e for e in events if "Bootstrap" in e["result_type"]]
  for event,name in zip(fits,ORDER,strict=True):
    check_model(event,name,summary,text)
  exports = [e["data"] for e in events if e["result_type"]=="ExportResult"]
  assert [(e["path"],e["dataset"]["row_count"]) for e in exports]==list(zip(OUTPUTS,[1700,4]))
  actual = read_csv(work/OUTPUTS[0])
  wanted = read_csv(ref/"refits.csv")
  assert len(actual)==len(wanted)==1700
  assert list(actual[0])==["seq","matrix_name","replicate","observation_count","slope_name","slope","intercept"]
  last = 0
  for i,(name,(prefix,_,n,b)) in enumerate(FITS.items(),1):
    for j in range(1,b+1):
      a,r = actual[last],wanted[last]
      assert int(a["seq"])==i and a["matrix_name"]==r["matrix_name"]==name
      assert int(a["replicate"])==int(r["replicate"])==j and a["slope_name"]==prefix+"lnwg"
      assert int(a["observation_count"])==int(r["observation_count"])==n
      for k in ("slope","intercept"):
        close(float(a[k]),r[k])
      last += 1
  assert events[-5]["data"]["rows"]==[[1700]]
  shown = events[-2]["data"]
  assert shown["headers"]==HEADER
  printed = text.split("\t".join(HEADER)+"\n")[1].splitlines()
  for i,(name,a,v) in enumerate(zip(FITS,read_csv(work/OUTPUTS[1]),shown["rows"],strict=True)):
    prefix,_,n,b = FITS[name]
    assert list(a)==HEADER and a["matrix_name"]==name and a["slope_name"]==prefix+"lnwg"
    assert int(a["observations"])==n and int(a["replications"])==b
    assert len(v)==6 and v[0]==name and v[3:]==[prefix+"lnwg",n,b]
    row = printed[i].split("\t")
    assert len(row)==6 and json.loads(row[0])==name and json.loads(row[3])==v[3]
    assert list(map(int,row[4:]))==[n,b]
    for k,j in enumerate([1,0],1):
      close(v[k],summary[name,j]["standard_error"])
      assert float(a[HEADER[k]])==float(row[k])==v[k]


def audit(events,text,work,ref,log):
  assert all(e["schema_version"]==1 and "error" not in e for e in events)
  cut = next(i for i,e in enumerate(events) if e["result_type"]=="TableResult"
             and e["data"]["headers"]==DIAGNOSTICS)+1
  audit_design(events[:cut],text,work,ref/"preparation",log)
  rows = read_csv(ref/"summary.csv")
  summary = {(r["matrix_name"],int(r["index"])):r for r in rows}
  assert len(summary)==len(rows)==8
  check_tables(events[cut:],text,work,ref,summary)
  historical(log,summary)


def main(binary,source,ref):
  raw = source/"MOM.dat"
  log = source/"mma21p2panmanual.txt"
  for path,digest in ((raw,SOURCE),(log,LOG),(source/"mma21p2panmanual.do",PROGRAM)):
    assert hashlib.sha256(path.read_bytes()).hexdigest()==digest,path
  with tempfile.TemporaryDirectory() as directory:
    base = Path(directory)
    for mode in ("text","json"):
      work = base/mode
      work.mkdir()
      subprocess.run(["sh",ROOT/"prepare.sh",raw,work/"MOM.csv"],check=True)
      before = (work/"MOM.csv").read_bytes()
      result = subprocess.check_output([binary,"--"+mode,"-f",ROOT/"manual_bootstrap_matrices.td"],cwd=work,text=True)
      assert before==(work/"MOM.csv").read_bytes()
      if mode=="text":
        text = result
        continue
      for name in ("MOM.csv","MOM2.csv","panel_native_between.csv",*OUTPUTS):
        assert (base/"text"/name).read_bytes()==(work/name).read_bytes()
      audit(list(map(json.loads,result.splitlines())),text,work,ref,log.read_text())
  print("Manual designs, 1,700 ordered refits, 64 summaries, four matrices and five identical exports verified")
  print("5/8 observed coefficients agree with the log, 8/8 at binary32. Historical random draws remain unverified.")


if __name__=="__main__":
  if len(sys.argv)!=4:
    raise SystemExit("usage: check_manual_bootstrap_matrices.py binary author_folder reference_folder")
  main(*(Path(p).resolve() for p in sys.argv[1:]))
