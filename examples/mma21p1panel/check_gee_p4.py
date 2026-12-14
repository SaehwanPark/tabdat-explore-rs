#!/usr/bin/env python3
"""Audit P4 input, working and group-adjusted inference, tables and predictions."""
from pathlib import Path
import json
import re
import subprocess
import sys
import tempfile

from check_comparisons import audit_text
from check_gee_comparison import METHODS, N, G, reference_covariances
from check_pooled_pivot import (
  HERE, SOURCE_FIELDS, check_inference, close, detailed, logged_fit, matrix,
  printed, rows, sources,
)

OUTPUT = "panel_gee_p4_predictions.csv"
ADJ = "unit_sandwich_G_over_G_minus_1"
DESIGNS = [*METHODS[:3],("pooled","unstr","gaussian_pooled_pivot_unstructured_gee",
                         "working_gaussian_pooled_pivot","PooledPivotGaussianGeeResult")]
TABLES = [["ind","indrob","exch","exchrob"],["ar1","ar1rob","unstr","unstrrob"]]
CORRECTION = G/(G-1)


def source_check(events,work,ref,raw,log):
  assert [e["result_type"] for e in events[:7]]==[
    "LoadResult","IsidResult","IsidResult","TableResult","TableResult","DescribeResult","SummarizeResult"]
  assert events[3]["data"]["rows"]==[[N]] and events[4]["data"]["rows"]==[[G]]
  d = events[5]["data"]["dataset"]
  assert d["row_count"]==N and [c["name"] for c in d["columns"]]==["source_row",*SOURCE_FIELDS]
  assert [c["data_type"] for c in d["columns"]]==["BIGINT"]+["DOUBLE"]*8
  entries = re.findall(r"^ +(\w+) +\| +(5320) +(\S+) +(\S+) +(\S+) +(\S+) *$",log,re.M)
  fields = ["count","mean","std_dev","minimum","maximum"]
  for k,a,b,t in zip(SOURCE_FIELDS,events[6]["data"]["rows"],rows(ref/"summary.csv"),entries,strict=True):
    assert k==a["variable"]==b["variable"]==t[0]
    for item,token in zip(fields,t[1:],strict=True):
      close(a[item],b[item],k+" "+item)
      assert printed(a[item],token)
  tokens = list(map(float,raw.read_text().split()))
  output = rows(work/OUTPUT)
  assert len(output)==N and len(tokens)==N*len(SOURCE_FIELDS)
  assert list(output[0])==["source_row",*SOURCE_FIELDS,*[
    prefix+"_"+key for _,prefix,*_ in DESIGNS for key in ("mean","residual")]]
  for i,row in enumerate(output):
    assert int(row["source_row"])==i+1
    assert [float(row[k]) for k in SOURCE_FIELDS]==tokens[8*i:8*i+8]
  return output


def historical(log,fits,tables,ref):
  [single] = rows(ref/"independent_binary32"/"fit.csv")
  single_beta = [float(single[k]) for k in ("intercept","slope")]
  problems = []
  for kind,fit in zip(("independent","exchangeable","ar 1","unstructured"),fits,strict=True):
    beta = [c["value"] for c in fit["working"]["coefficients"]]
    for method,(_,tokens) in zip(("working","sandwich"),logged_fit(log,kind),strict=True):
      vals = detailed(beta,fit["phi"],fit[method]["covariance"])
      assert len(vals)==len(tokens)==15
      for j,(v,token) in enumerate(zip(vals,tokens,strict=True)):
        if not printed(v,token):
          problems.append((kind,method,j))
          prefix = "working" if method=="working" else "unit"
          cov = [[float(single[f"{prefix}_covariance_{k}"]) for k in pair]
                 for pair in (("aa","ab"),("ab","bb"))]
          assert printed(detailed(single_beta,float(single["scale"]),cov)[j],token)
  assert problems==[("independent","working",3),*[("independent","sandwich",i) for i in [3,8,13]]]
  for names,table in zip(TABLES,tables,strict=True):
    header = re.search(r"^ +Variable +\| +"+" +".join(names)+r" *$",log,re.M)
    block = log[header.end():].split("legend:",1)[0]
    lines = [line.split("|") for line in block.splitlines() if "|" in line]
    assert [part[0].strip() for part in lines]==["lnwg","","_cons","","N","ll","r2","tss","rss","mss","rmse","df_r"]
    models = table["models"]
    for j,(_,line) in enumerate(lines[:5]):
      for m,token in zip(models,line.split(),strict=True):
        if j==4:
          actual = m["observation_count"]
        else:
          actual = m["coefficients"][int(j<2)][["value","standard_error"][j%2]]
        assert printed(actual,token),(m["name"],token,actual)
    assert all(not right.strip() for _,right in lines[5:])
    for m in models:
      assert all(m[k] is None for k in ["log_likelihood","r_squared","root_mse","df_residual","inference_degrees_of_freedom"])
      assert not any(k in m for k in ("linear_panel_statistics","total_sum_of_squares","rss","mss"))


def audit(events,text,work,ref,raw,log):
  assert all(e["schema_version"]==1 and "error" not in e for e in events)
  assert len(events)==30 and events[-1]["result_type"]=="ExportResult"
  assert events[-1]["data"]["path"]==OUTPUT and events[-1]["data"]["dataset"]["row_count"]==N
  output = source_check(events,work,ref,raw,log)
  labels = [str(int(float(r["id"]))) for r in output]
  sample = dict(total_observations=N,dropped_observations=0)
  tables = [e["data"] for e in events if e["result_type"]=="EstimateTableResult"]
  audit_text(text,tables,TABLES)
  assert text.count("Unit sandwich covariance uses G/(G-1)")==4
  assert text.count("GEE sandwich multiplier\tNA\t1.001883\tNA\t1.001883")==2
  assert "Zero score weight at [1983.0]" in text
  for t,names in zip(tables,TABLES,strict=True):
    assert t["parameter_names"]==["intercept","lnwg"]
    assert [m["name"] for m in t["models"]]==names
  models = [m for table in tables for m in table["models"]]
  fits = []
  for i,(kind,prefix,estimator,working_label,result) in enumerate(DESIGNS):
    block = events[7+i*5:12+i*5]
    assert [e["result_type"] for e in block]==[
      result,"EstimateStoreResult","EstimateStoreResult","PredictionResult","PredictionResult"]
    b = block[0]["data"]
    fits.append(b)
    assert b["sample"]==sample and b["group_count"]==G and b["observation_count"]==N
    assert b["include_intercept"] and b["outcome"]=="lnhr" and b["predictors"]==["lnwg"]
    assert b["entity_variable"]=="id" and b["converged"]
    assert b["covariance_correction"]==b["sandwich"]["group_adjustment"]==CORRECTION
    assert b["sandwich_covariance"]==ADJ and "group_adjustment" not in b["working"]
    assert b["reference_distribution"]=="asymptotic_standard_normal"
    assert b["joint_test_reference"]=="asymptotic_chi_square" and b["confidence_level"]==95
    assert b["scale"]=="pearson_rss_over_n"
    time = "year" if i>=2 else None
    if time:
      assert b["time_variable"]==time and b["time_values"]==list(range(1979,1989))
    path = ref/"base"/kind
    [fit] = rows(path/"fit.csv")
    beta = [float(fit[k]) for k in ("intercept","slope")]
    close(b["phi"],fit["scale"],kind+" phi",1e-11)
    panel = dict(entity_variable="id",time_variable=time,group_count=G,
                 intercept_convention="population_mean_intercept")
    if kind=="pooled":
      diag = b["pooled_pivot"]
      assert diag["score_observation_count"]==4788 and diag["zero_weight_time_values"]==[1983]
      panel["pooled_pivot"] = diag
      cov = dict(working=matrix(path/"working.csv"),sandwich=matrix(path/"adjusted.csv"))
      fields = ("mean","residual")
    else:
      assert "pooled_pivot" not in b
      close(b["rho"],fit["working_correlation"],kind+" rho",1e-11)
      cov = reference_covariances(path,kind,fit)
      cov["sandwich"] = [[v*CORRECTION for v in row] for row in cov["sandwich"]]
      fields = ("fitted_mean","residual") if i==0 else ("gee_mean","gee_residual")
    for j,key in enumerate(("working","sandwich")):
      m = models[2*i+j]
      assert m["name"]==block[1+j]["data"]["name"]==prefix+("rob" if j else "")
      assert m["estimator"]==block[1+j]["data"]["estimator"]==estimator
      assert m["observation_count"]==N and m["outcome"]==b["outcome"] and m["predictors"]==b["predictors"]
      assert m["include_intercept"] and m["reference_distribution"]==b["reference_distribution"]
      assert m["covariance"]==(ADJ if j else working_label)
      assert m["panel"]==(panel|({"sandwich_adjustment":CORRECTION} if j else {}))
      assert m["cluster_count"]==(G if j else None) and m["cluster_variable"]==("id" if j else None)
      assert m["sample"]==dict(**sample,weights=None,retained_indices=list(range(N)),cluster_groups=labels)
      check_inference(b[key],m,beta,cov[key],kind+"."+key)
    for j,(a,r) in enumerate(zip(output,rows(path/"predictions.csv"),strict=True),1):
      assert int(r["source_row"])==j
      for label,field in zip(("mean","residual"),fields,strict=True):
        close(a[prefix+"_"+label],r[field],f"{prefix} {label} row {j}",1e-10)
  historical(log,fits,tables,ref)


def main(binary,source,ref):
  raw,log = sources(source)
  with tempfile.TemporaryDirectory() as directory:
    base = Path(directory)
    for mode in ("text","json"):
      work = base/mode
      work.mkdir()
      subprocess.run(["sh",HERE/"prepare.sh",raw,work/"MOM.csv"],check=True)
      before = (work/"MOM.csv").read_bytes()
      result = subprocess.check_output([binary,"--"+mode,"-f",HERE/"gee_p4.td"],cwd=work,text=True)
      assert before==(work/"MOM.csv").read_bytes()
      if mode=="text":
        text = result
        continue
      assert (work/OUTPUT).read_bytes()==(base/"text"/OUTPUT).read_bytes()
      audit(list(map(json.loads,result.splitlines())),text,work,ref,raw,log)
  print("P4 verified 40 summaries, 8 full named reports and 42,560 source-ordered predictions")
  print("Both tables match 40 populated and 56 blank entries. 116/120 detailed fields agree directly.")
  print("A separate binary32 QR fit reconciles the four independent-working differences.")


if __name__=="__main__":
  if len(sys.argv)!=4:
    raise SystemExit("usage: check_gee_p4.py binary author_folder reference_folder")
  main(*(Path(p).resolve() for p in sys.argv[1:]))
