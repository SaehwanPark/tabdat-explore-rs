#!/usr/bin/env python3
"""Verify pooled-pivot Gaussian GEE and isolate the logged covariance correction."""
from decimal import Decimal
import hashlib
import json
import math
from pathlib import Path
import re
from statistics import NormalDist
import subprocess
import sys
import tempfile

from check_gee_comparison import SOURCE_FIELDS, SOURCE_SHA256, check_inference, close, rows

HERE = Path(__file__).resolve().parent
PROGRAM = "dde40722e3de67cb2b447792e28ffc14e7b6144ad6dae89ecb23f0e0fa694b6f"
LOG = "eac03f7c644eb141819c31d6d39617a5e6616e979db5effecb8c7f332d34465b"
OUTPUT = "panel_pooled_pivot_predictions.csv"
BASE = "panel_gee_comparison_predictions.csv"
SYNTHETIC = HERE/"../../tests/fixtures/mma21_gaussian_pa/negative_inputs.csv"


def sources(source):
  raw = source/"MOM.dat"
  log = source/"mma21p4pangls.txt"
  for path,digest in ((raw,SOURCE_SHA256),(log,LOG),(source/"mma21p4pangls.do",PROGRAM)):
    assert hashlib.sha256(path.read_bytes()).hexdigest()==digest,path
  return raw,log.read_text()


def matrix(path):
  data = rows(path)
  assert len(data)==2 and all(len(r)==2 for r in data)
  return [list(map(float,r.values())) for r in data]


def printed(value,token):
  v = Decimal(token)
  return abs(Decimal(str(value))-v)<=Decimal(5).scaleb(v.as_tuple().exponent-1)


def logged_fit(log,kind):
  blocks = re.split(r"^\. xtgee lnhr lnwg, corr\("+re.escape(kind)+r"\) ",log,flags=re.M)
  assert len(blocks)==3
  for i,part in enumerate(blocks[1:]):
    part = part.split("\n. ",1)[0]
    assert (" robust" in part.splitlines()[0])==bool(i)
    steps = re.findall(r"^Iteration \d+: tolerance = (\S+)",part,re.M)
    scale,p = re.search(r"Scale parameter: +(\S+) +Prob > chi2 += +(\S+)",part).groups()
    wald = re.search(r"Wald chi2\(1\) += +(\S+)",part).group(1)
    coeff = re.findall(r"^ +(\w+) +\| +(\S+) +(\S+) +(\S+) +(\S+) +(\S+) +(\S+)\s*$",part,re.M)
    assert [c[0] for c in coeff]==["lnwg","_cons"]
    yield steps,[scale,wald,p,*coeff[0][1:],*coeff[1][1:]]


def detailed(beta,scale,cov):
  result = []
  q = NormalDist().inv_cdf(.975)
  for j in [1,0]:
    b = beta[j]
    se = math.sqrt(cov[j][j])
    z = b/se
    p = math.erfc(abs(z)/math.sqrt(2))
    if j==1:
      result.extend([scale,z*z,p])
    result.extend([b,se,z,p,b-q*se,b+q*se])
  return result


def historical(log,ref,b):
  single = ref/"binary32"
  [fit] = rows(single/"fit.csv")
  single_beta = [float(fit[k]) for k in ("intercept","slope")]
  beta = [c["value"] for c in b["working"]["coefficients"]]
  single_steps = [float(r["change"]) for r in rows(single/"updates.csv")]
  differences = []
  for i,(steps,tokens) in enumerate(logged_fit(log,"unstructured")):
    assert len(steps)==4 and len(tokens)==15
    matrix_name = "adjusted" if i else "working"
    v = detailed(single_beta,float(fit["scale"]),matrix(single/(matrix_name+".csv")))
    if i:
      cov = [[x*532/531 for x in row] for row in b["sandwich"]["covariance"]]
    else:
      cov = b["working"]["covariance"]
    dense = matrix(ref/"pooled"/(matrix_name+".csv"))
    for pair,expected in zip(cov,dense,strict=True):
      for a,c in zip(pair,expected,strict=True):
        close(a,c,matrix_name,1e-11)
    values = detailed(beta,b["phi"],cov)
    for j,(actual,probe,token) in enumerate(zip(
        b["pooled_pivot"]["relative_changes"]+values,single_steps+v,steps+tokens,strict=True)):
      if not printed(actual,token):
        differences.append((i,j))
        if j==3:
          # Both precisions miss the last update's printed rounding interval.
          assert token=="4.230e-07" and not printed(probe,token)
          assert all(printed(v,"4.229e-07") for v in (actual,probe))
        else:
          assert printed(probe,token),(i,j,actual,probe,token)
  assert differences==[(0,0),(0,3),(1,0),(1,3)],differences


def audit(events,text,work,ref,source):
  assert all(e["schema_version"]==1 and "error" not in e for e in events)
  assert [e["result_type"] for e in events[-7:]]==[
    "PooledPivotGaussianGeeResult","EstimateStoreResult","EstimateStoreResult",
    "PredictionResult","PredictionResult","EstimateTableResult","ExportResult"]
  original = rows(source)
  prior = rows(work/BASE)
  combined = rows(work/OUTPUT)
  expected = rows(ref/"predictions.csv")
  n = len(original)
  g = n//10
  assert len(prior)==len(combined)==len(expected)==n==g*10
  assert events[-1]["data"]["path"]==OUTPUT and events[-1]["data"]["dataset"]["row_count"]==n
  assert list(combined[0])==[*prior[0],"pivot_mean","pivot_residual"]
  b = events[-7]["data"]
  assert b["outcome"]=="lnhr" and b["predictors"]==["lnwg"] and b["include_intercept"]
  assert b["entity_variable"]=="id" and b["time_variable"]=="year"
  assert b["observation_count"]==n and b["group_count"]==g and b["period_count"]==10
  assert b["time_values"]==list(range(1979,1989))
  assert b["sample"]==dict(total_observations=n,dropped_observations=0)
  assert b["estimator"]=="gaussian_identity_unstructured_pooled_pivot_gee"
  assert b["scale"]=="pearson_rss_over_n" and b["covariance_correction"]==1
  assert b["correlation"]=="balanced_unstructured_pooled_positive_pivots"
  assert b["sandwich_covariance"]=="uncorrected_panel_cluster_sandwich"
  assert b["reference_distribution"]=="asymptotic_standard_normal" and b["confidence_level"]==95
  assert b["converged"] and b["max_abs_scaled_score"]<=1e-6
  [fit] = rows(ref/"fit.csv")
  close(b["phi"],fit["scale"],"phi",1e-11)
  close(b["max_abs_scaled_score"],fit["guard"],"guard",1e-11)
  diag = b["pooled_pivot"]
  assert diag["pivot_tolerance"]==1e-12
  periods = rows(ref/"periods.csv")
  assert len(periods)==10 and [int(row["time"]) for row in periods]==b["time_values"]
  idx = [i for i,row in enumerate(periods) if row["score"]=="1"]
  zero = [1979+j for j in range(10) if j not in idx]
  assert zero==([1983] if n==5320 else [1982,1983,1985,1986])
  assert diag["score_time_values"]==[1979+j for j in idx]
  assert diag["zero_weight_time_values"]==zero
  count = g*len(idx)
  assert diag["score_observation_count"]==count
  assert f"Positive pivots give {count} score rows at {diag['score_time_values']}" in text
  assert f"Zero score weight at {diag['zero_weight_time_values']}" in text
  assert f"GEE score rows\tNA\tNA\t{count}\t{count}" in text
  candidate = diag["candidate_matrix"]
  assert [len(r) for r in candidate]==[10]*10
  for i,row in enumerate(periods):
    assert len(row)==12
    for j,v in enumerate(list(row.values())[2:]):
      close(candidate[i][j],v,"pooled matrix",1e-11)
  assert b["correlation_matrix"]==[[candidate[i][j] for j in idx] for i in idx]
  changes = rows(ref/"updates.csv")
  assert b["iterations"]==len(changes) and float(changes[0]["min_eigen"])<0
  for actual,wanted in zip(diag["relative_changes"],changes,strict=True):
    close(actual,wanted["change"],"relative change",1e-11)

  report = events[-2]["data"]
  assert report["parameter_names"]==["intercept","lnwg"]
  assert len(report["models"])==4 and report["models"][:2]==events[-9]["data"]["models"][2:]
  labels = [str(int(float(r["id"]))) for r in original]
  beta = [float(fit[k]) for k in ("intercept","slope")]
  for i,(key,name) in enumerate([("working","pivot_work"),("sandwich","pivot_raw")]):
    m = report["models"][2+i]
    assert m["name"]==events[-6+i]["data"]["name"]==name
    assert m["estimator"]==events[-6+i]["data"]["estimator"]=="gaussian_pooled_pivot_unstructured_gee"
    assert m["outcome"]==b["outcome"] and m["predictors"]==b["predictors"] and m["include_intercept"]
    assert m["panel"]==dict(entity_variable="id",time_variable="year",group_count=g,
                            intercept_convention="population_mean_intercept",pooled_pivot=diag)
    assert m["sample"]==dict(**b["sample"],retained_indices=list(range(n)),weights=None,cluster_groups=labels)
    assert m["covariance"]==("unit_sandwich_uncorrected" if i else "working_gaussian_pooled_pivot")
    assert m["observation_count"]==n and m["reference_distribution"]==b["reference_distribution"]
    assert m["cluster_count"]==(g if i else None) and m["cluster_variable"]==("id" if i else None)
    assert all(m[k] is None for k in ("log_likelihood","r_squared","df_residual","inference_degrees_of_freedom"))
    check_inference(b[key],m,beta,matrix(ref/(key+".csv")),key)
  for i,(raw,prev,a,r) in enumerate(zip(original,prior,combined,expected,strict=True),1):
    assert int(a["source_row"])==int(r["source_row"])==i
    assert all(float(raw[k])==float(a[k]) for k in SOURCE_FIELDS)
    assert all(a[k]==prev[k] for k in prev)
    for key in ("mean","residual"):
      close(a["pivot_"+key],r[key],f"{key} row {i}",1e-10)
  return b


def main(binary,source,ref):
  raw,log = sources(source)
  with tempfile.TemporaryDirectory() as directory:
    base = Path(directory)
    for design in ("pooled","synthetic"):
      for mode in ("text","json"):
        work = base/design/mode
        work.mkdir(parents=True)
        input_file = work/"MOM.csv"
        if design=="pooled":
          subprocess.run(["sh",HERE/"prepare.sh",raw,input_file],check=True)
        else:
          input_file.write_bytes(SYNTHETIC.read_bytes())
        before = input_file.read_bytes()
        output = subprocess.check_output([binary,"--"+mode,"-f",HERE/"pooled_pivot.td"],cwd=work,text=True)
        assert input_file.read_bytes()==before
        if mode=="text":
          text = output
          continue
        for filename in ("MOM.csv",BASE,OUTPUT):
          assert (work/filename).read_bytes()==(work.parent/"text"/filename).read_bytes()
        events = list(map(json.loads,output.splitlines()))
        b = audit(events,text,work,ref/design,input_file)
        if design=="pooled":
          (work/"output.jsonl").write_text("\n".join(output.splitlines()[:-7])+"\n")
          subprocess.run([sys.executable,HERE/"check_gee_comparison.py",work,ref,raw],check=True)
          historical(log,ref,b)
  print("Pooled-pivot matrix, inference and 11,280 predictions on 5,320 and 320 rows verified")
  print("With G/(G-1), all 30 reported fit fields and 4/8 updates agree. Binary32 adds both first updates. Both final updates differ.")


if __name__=="__main__":
  if len(sys.argv)!=4:
    raise SystemExit("usage: check_pooled_pivot.py binary author_folder reference_folder")
  main(*(Path(p).resolve() for p in sys.argv[1:]))
