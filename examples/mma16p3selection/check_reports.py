#!/usr/bin/env python3
"""Run Table 16.1 and verify the two-part and joint or two-step reports."""
from decimal import Decimal
from pathlib import Path
import hashlib
import json
import math
import re
import shutil
import subprocess
import sys
import tempfile

import check_reference as baseline

HERE = Path(__file__).resolve().parent
OUTPUT = "mma16p3selection_predictions.csv"
NAMES = ["twoparta","twopartb","heck2step","heckmle"]
TERMS = ["intercept",*baseline.FIELDS[3:]]
CONVENTIONS = [
  "bernoulli_coefficients","ols_coefficients_excluding_profiled_variance",
  "two_step_augmented_outcome_and_probit","joint_outcome_selection_lnsigma_athrho",
]


def near(actual,gold,absolute=1e-8,relative=0):
  if gold=="":
    assert actual is None
    return
  a,b = float(actual),float(gold)
  assert math.isfinite(a) and math.isfinite(b)
  assert math.isclose(a,b,abs_tol=absolute,rel_tol=relative),(a,b,absolute,relative)


def independent(saved,criteria,ref):
  for i,row in enumerate(baseline.read_csv(ref/"criteria.csv")):
    name = row["name"]
    c = criteria[name]
    assert c["parameter_count_convention"]==CONVENTIONS[i]
    assert c["parameter_count"]==int(row["parameter_count"])
    assert saved[name]["observation_count"]==int(row["observation_count"])
    near(saved[name]["log_likelihood"],row["log_likelihood"],1e-7)
    for field in ("aic","bic"):
      near(c[field],row[field],2e-7)
  records = baseline.read_csv(ref/"coefficients.csv")
  assert len(records)==111
  seen = set()
  for row in records:
    name,block,term = row["model"],row["block"],row["term"]
    model = saved[name]
    source = model if block=="coefficients" else model["limited_outcome"]
    c, = [v for v in source[block] if v["name"]==term]
    seen.add((name,block,term))
    # Compare small probability tails relatively. z amplifies the
    # coefficient differences when a reported SE is small.
    joint = name=="heckmle"
    near(c["value"],row["value"],1e-6 if joint else 1e-8)
    near(c["standard_error"],row["standard_error"],1e-8)
    near(c["statistic"],row["statistic"],5e-6 if joint else 1e-8)
    near(c["p_value"],row["p_value"],0,5e-5 if joint else 1e-8)
  assert len(seen)==111
  extra = saved["heckmle"]["limited_outcome"]
  for row in baseline.read_csv(ref/"parameters.csv"):
    key = row["name"]
    near(extra[key],row["value"],1e-6)
    near(extra[key+"_standard_error"],row["standard_error"],1e-8)
    for actual,side in zip(extra[key+"_confidence_interval"],["lower","upper"],strict=True):
      near(actual,row[side],1e-6)
  lr, = baseline.read_csv(ref/"independence.csv")
  near(extra["independent_log_likelihood"],lr["independent"],1e-7)
  near(extra["independence_lr_chi_square"],lr["lr"],1e-7)
  near(extra["independence_lr_p_value"],lr["p_value"],0,1e-7)


def snapshot(events):
  assert len(events)==22 and all(e["schema_version"]==1 and "error" not in e for e in events)
  assert events[21]["result_type"]=="ExportResult" and events[21]["data"]["path"]==OUTPUT
  for index,(name,i) in enumerate(zip(["twoparta","twopartb","heckmle","heck2step"],[2,5,8,14],strict=True),1):
    assert events[i]["result_type"]=="EstimateStoreResult"
    assert events[i]["data"]["name"]==name and events[i]["data"]["stored_count"]==index
  p,o,m,h = [events[i]["data"] for i in (1,4,7,13)]
  saved = {}
  criteria = {}
  for i,names in zip([19,20],[NAMES[:2],NAMES[2:]],strict=True):
    table = events[i]
    assert table["result_type"]=="EstimateTableResult"
    data = table["data"]
    assert data["parameter_names"]==TERMS+([] if i==19 else ["mills_coefficient"])
    assert [row["name"] for row in data["criteria"]]==names
    assert [row["name"] for row in data["models"]]==names
    saved.update((r["name"],r) for r in data["models"])
    criteria.update((r["name"],r) for r in data["criteria"])
  full,selected = m["samples"]["selection"],m["samples"]["outcome"]
  for name,fit in zip(NAMES,[p,o,h,m],strict=True):
    report = saved[name]
    assert report["sample"]==(selected if name=="twopartb" else full)
    for field in ("observation_count","outcome","predictors","include_intercept","covariance","covariance_matrix"):
      assert report[field]==fit[field],(name,field)
    assert report["reference_distribution"]==("student_t" if name=="twopartb" else "asymptotic_standard_normal")
    assert report["inference_degrees_of_freedom"]==(4263 if name=="twopartb" else None)
    live = fit["estimates"]["outcome"] if name=="heckmle" else fit["coefficients"]
    assert [c["name"] for c in report["coefficients"]]==TERMS+(["mills_coefficient"] if name=="heck2step" else [])
    for c,f in zip(report["coefficients"],live,strict=True):
      for field in ("name","value","standard_error","statistic","p_value"):
        assert c[field]==f[field]
    if name in NAMES[:2]:
      assert "limited_outcome" not in report
      assert report["log_likelihood"]==fit["log_likelihood"]
      assert report["covariance_parameter_names"]==TERMS
      continue
    extra = report["limited_outcome"]
    assert extra["method"]==report["estimator"]==("heckman_ml" if name=="heckmle" else "heckman_two_step")
    assert extra["selected_count"]==4281 and extra["unselected_count"]==1293
    assert extra["selected_sample"]==selected and extra["selection_outcome"]=="DMED"
    assert extra["selection_predictors"]==TERMS[1:] and extra["excluded_selection_predictors"]==[]
    assert extra["selection_covariance_parameter_names"]==TERMS
    if name=="heck2step":
      assert report["log_likelihood"] is None and report["log_likelihood_convention"] is None
      assert report["covariance_parameter_names"]==TERMS+["mills_coefficient"]
      for field in ("selection_coefficients","selection_covariance_matrix","selection_log_likelihood","sigma","rho"):
        assert extra[field]==h[field]
      continue
    assert report["log_likelihood"]==m["likelihood"]["joint"]
    assert report["log_likelihood_convention"]=="iid_joint_gaussian_selection"
    assert report["covariance_parameter_names"]==m["covariance_parameter_names"]==[
      *(eq+":"+term for eq in ["outcome","selection"] for term in TERMS),"lnsigma","athrho"]
    assert extra["selection_covariance"]=="joint_observed_information_selection_block"
    assert extra["selection_covariance_matrix"]==[row[18:36] for row in m["covariance_matrix"][18:36]]
    assert extra["selection_coefficients"]==m["estimates"]["selection"]
    assert extra["selection_log_likelihood"] is None
    assert extra["ancillary_coefficients"]==m["estimates"]["ancillary"]
    for key in ("rho","sigma","lambda"):
      assert extra[key]==m[key]["value"]
      for suffix in ("standard_error","confidence_interval"):
        assert extra[key+"_"+suffix]==m[key][suffix]
    for field in ("independence_lr_chi_square","independence_lr_p_value"):
      assert extra[field]==m["likelihood"][field]
    assert extra["independent_log_likelihood"]==m["likelihood"]["independent"]
    near(extra["independent_log_likelihood"],p["log_likelihood"]+o["log_likelihood"],1e-7)
  return saved,criteria,(p,o,m,h)


def printed(x,token):
  if x is None:
    return token in ("",".")
  if token in ("","."):
    return False
  threshold = Decimal(5).scaleb(Decimal(token).as_tuple().exponent-1)
  return abs(Decimal(str(x))-Decimal(token))<=threshold


def historical(log,criteria,p,o,m,h):
  pairs = log.split(". estimates table ")[1:]
  assert len(pairs)==2
  assert pairs[0].startswith("twoparta twopartb,") and pairs[1].startswith("heck2step heckmle,")
  mismatches = []
  n = absent = 0
  joint = m["likelihood"]["joint"]
  rows = []
  def block(left,right):
    for i in [*range(1,18),0]:
      assert left[i]["name"]==right[i]["name"]
      rows.append(("_cons" if i==0 else left[i]["name"],left[i],right[i]))
  for panel,source in enumerate(pairs):
    lines = [line.split("|") for line in source.split("legend:")[0].splitlines() if "|" in line]
    lines = iter((tag.strip(),[rest[:13].strip(),rest[13:].strip()]) for tag,rest in lines
                 if tag.strip() not in ("Variable","LNMED","DMED","mills","athrho","lnsigma","Statistics"))
    rows.clear()
    if panel==0:
      block(p["coefficients"],o["coefficients"])
      counts = (5574,4281)
      rank = (18,18)
      ll = (p["log_likelihood"],o["log_likelihood"])
    else:
      block(h["coefficients"],m["estimates"]["outcome"])
      block(h["selection_coefficients"],m["estimates"]["selection"])
      rows.append(("lambda",h["coefficients"][-1],{}))
      for c in m["estimates"]["ancillary"][::-1]:
        rows.append(("_cons",{},c))
      counts = (5574,5574)
      rank = (37,38)
      ll = (None,joint)
    def compare(tag,values,field):
      nonlocal n,absent
      label,tokens = next(lines)
      assert label==tag,(label,tag)
      for j,(v,t) in enumerate(zip(values,tokens,strict=True)):
        if v is None:
          absent += 1
        else:
          n += 1
        if not printed(v,t):
          mismatches.append((panel,j,n,field,tag,t,v))
    for name,left,right in rows:
      compare(name,(left.get("value"),right.get("value")),"coefficient")
      compare("",(left.get("statistic"),right.get("statistic")),"statistic")
    compare("N",counts,"N")
    compare("ll",ll,"ll")
    names = NAMES[:2] if panel==0 else NAMES[2:]
    assert tuple(criteria[name]["parameter_count"] for name in names)==rank
    compare("rank",rank,"rank")
    for key in ("aic","bic"):
      compare(key,[criteria[name][key] for name in names],key)
    assert next(lines,None) is None
  total = re.search(r"(?m)^lltwopart = +(-[\d.]+)",log)[1]
  assert printed(p["log_likelihood"]+o["log_likelihood"],total)
  assert (n,absent)==(239,9) and not mismatches,mismatches


def main(binary,source):
  with tempfile.TemporaryDirectory() as directory:
    work = Path(directory)
    for name,digest in baseline.SOURCE_HASHES.items():
      shutil.copyfile(source/name,work/name)
      assert hashlib.sha256((work/name).read_bytes()).hexdigest()==digest
    data = "mma16p3selection.csv"
    raw = "mma16p3selection.asc"
    with (work/data).open("xb") as output:
      subprocess.run(["awk","-f",HERE/"mma16p3selection_to_csv.awk",raw],
                     cwd=work,stdout=output,check=True)
    quantities = "reference_quantities.csv"
    subprocess.run(["Rscript","--vanilla",HERE/"reference_selection.R",raw,quantities,
                    "reference_predictions.csv"],cwd=work,check=True)
    subprocess.run(["Rscript","--vanilla",HERE/"reference_reports.R",quantities,"reports"],
                   cwd=work,check=True)
    for mode,suffix in (("text","txt"),("json","jsonl")):
      run = work/mode
      run.mkdir()
      shutil.copyfile(work/data,run/data)
      with (work/("native."+suffix)).open("xb") as output:
        subprocess.run([binary,"--"+mode,"-f",HERE/"reports.td"],cwd=run,stdout=output,check=True)
    assert (work/"text"/OUTPUT).read_bytes()==(work/"json"/OUTPUT).read_bytes()
    shutil.copyfile(work/"text"/OUTPUT,work/OUTPUT)
    baseline.main(work)
    screen = (work/"native.txt").read_text()
    for token in ("AIC\t5417.153638\t15022.998033","BIC\tNA\t20668.003959",
                  "ML independence LR chi2(1)\tNA\t27.930704",
                  "ML independence p-value\tNA\t1.257386e-7",
                  "Coefficient count\t37\t38","Selection log likelihood\t-2690.576819\tNA"):
      assert token in screen,token
    events = list(map(json.loads,(work/"native.jsonl").read_text().splitlines()))
    saved,criteria,fits = snapshot(events)
    historical((work/"mma16p3selection.txt").read_text(),criteria,*fits)
    independent(saved,criteria,work/"reports")
  print("Verified four saved reports and two source panels with 239 numbers and nine unavailable cells.")
  print("Checked 111 coefficient rows, scale and correlation, the independence test and the three likelihood criteria pairs.")


if __name__=="__main__":
  if len(sys.argv)!=3:
    raise SystemExit("usage: check_reports.py binary author_folder")
  main(*(Path(p).resolve() for p in sys.argv[1:]))
