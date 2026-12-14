#!/usr/bin/env python3
"""Check both trimming rules and every CLAD refit independently."""
import importlib.util
import json
import math
from pathlib import Path
import re
import shutil
import struct
import subprocess
import sys
import tempfile

from check_figure import HERE, author, printed, rows

OUTPUT = "mma16_clad_predictions.csv"
NAMES = ["intercept","lnwage"]
SAMPLE = dict(total_observations=200,dropped_observations=0,
              retained_indices=list(range(200)),weights=None,cluster_groups=None)


def close(x,y,*,probability=False):
  a,b = float(x),float(y)
  assert math.isfinite(a) and math.isfinite(b)
  if probability and b!=0:
    assert math.isclose(a,b,rel_tol=1e-8),(x,y)
  else:
    assert math.isclose(a,b,abs_tol=2e-9,rel_tol=1e-11),(x,y)


def check_tobit(fit,ref):
  assert fit["sample"]==SAMPLE and fit["observation_count"]==200
  assert fit["left_censored_count"]==70 and fit["uncensored_count"]==130
  assert fit["reference_distribution"]=="asymptotic_standard_normal"
  assert fit["lower_limit"]==0 and fit["include_intercept"] and fit["converged"]
  assert fit["covariance_parameter_names"]==NAMES+["lnsigma"]
  count = 0
  for r in rows(ref/"tobit.csv"):
    key,i,j = r["quantity"],int(r["i"])-1,int(r["j"])-1
    if key.startswith("coefficient_"):
      value = fit["coefficients"][i][key.removeprefix("coefficient_")]
    elif key=="joint_covariance":
      value = fit["covariance_matrix"][i][j]
    elif key=="mean_probability_gradient":
      value = fit[key][i]
    elif key in ("log_likelihood","null_log_likelihood","likelihood_ratio","likelihood_ratio_df",
                 "likelihood_ratio_p_value","mean_uncensored_probability"):
      value = fit[key]
    elif key in ("sigma","log_sigma","log_sigma_standard_error"):
      value = fit["scale"][{"sigma":"value","log_sigma":"log_value","log_sigma_standard_error":"log_standard_error"}[key]]
    elif key.startswith("sigma_"):
      value = fit["scale"][key.removeprefix("sigma_")]
    else:
      continue
    close(value,r["value"],probability=key.endswith("p_value"))
    count += 1
  assert count==36


def check_fit(fit,ref,key,indices):
  assert fit["outcome"]=="ycens" and fit["predictor"]=="lnwage" and fit["lower_limit"]==0
  assert fit["drop_boundary"]==(key=="positive")
  assert fit["sample"]==SAMPLE and fit["include_intercept"]
  assert fit["observation_count"]==200 and fit["censored_count"]==70
  assert fit["estimator"]=="local_iteratively_trimmed_lower_censored_lad"
  assert fit["rng"]=="xoshiro256++/splitmix64/u64-rejection-v1"
  assert fit["seed"]=="10101" and fit["replications"]==100 and fit["symmetric_df"]==99
  assert fit["confidence_level"]==95 and fit["covariance"]=="iid_pairs_b_minus_1"
  assert fit["index_base"]==0 and fit["index_population"]=="ordered_complete_cases"
  assert fit["interval_method"]=="symmetric_t_b_minus_1_percentile_and_bc_type_2"
  assert fit["covariance_parameter_names"]==NAMES
  assert [c["name"] for c in fit["coefficients"]]==NAMES
  def read(label):
    return rows(ref/f"{key}_{label}.csv")
  p, = read("point")
  assert fit["final_indices"]==[int(v["index"]) for v in read("indices")]
  assert fit["final_observation_count"]==len(fit["final_indices"])==int(p["final_observation_count"])
  assert fit["removed_above_limit"]==int(p["removed_above_limit"])==0
  close(fit["final_pseudo_r_squared"],p["final_pseudo_r_squared"])
  assert len(fit["passes"])==int(p["passes"])==7
  for actual,expected in zip(fit["passes"],read("passes"),strict=True):
    assert set(actual)==set(expected)
    for name in expected:
      close(actual[name],expected[name])
  pair, = rows(ref/"pair.csv")
  assert (pair["source_left"],pair["source_right"])==("135","40")
  for line,expected in ((fit["fitted"],p),(fit["better_pair_line"],pair)):
    for field in ("intercept","slope","absolute_loss","above_limit_count"):
      close(line[field],expected[field])
  assert fit["better_pair_line"]["absolute_loss"]<fit["fitted"]["absolute_loss"]
  for i,(c,row) in enumerate(zip(fit["coefficients"],read("covariance"),strict=True)):
    close(c["estimate"],p["intercept" if i==0 else "slope"])
    for j,name in enumerate(("intercept","slope")):
      close(fit["covariance_matrix"][i][j],row[name])
  coeff = read("coefficients")
  assert len(coeff)==4
  for i,row in enumerate(coeff):
    c = fit["coefficients"][i//2]
    assert row["bound"]==("lower","upper")[i%2]
    for field,token in row.items():
      if field!="bound":
        actual = c[field][i%2] if isinstance(c[field],list) else c[field]
        close(actual,token)
  maximum_error = 0
  assert len(fit["draws"])==100
  for draw,expected,ids in zip(fit["draws"],read("draws"),indices,strict=True):
    assert draw["indices"]==ids
    for j,field in enumerate(("intercept","slope")):
      value = draw["coefficients"][j]
      close(value,expected[field])
      maximum_error = max(maximum_error,abs(value-float(expected[field])))
    for field in ("absolute_loss","passes","above_limit_count","final_observation_count","removed_above_limit"):
      close(draw[field],expected[field])
  assert sum(d["removed_above_limit"]>0 for d in fit["draws"])==(60 if key=="positive" else 0)
  return maximum_error


def logged(log,fit):
  tail = log.split(". clad ycens lnwage, reps(100) ll(0)")[1]
  assert "Initial sample size = 200\nFinal sample size = 159" in tail
  assert printed(fit["final_pseudo_r_squared"],tail.split("Pseudo R2 = ")[1].splitlines()[0])
  block = re.findall(r"(?m)^\s*(lnwage|const) \|\s+100\s+(.*)  \(N\)\s+\|\s+(.*)\(P\)\s+\|\s+(.*)\(BC\)",tail)
  assert [row[0] for row in block]==["lnwage","const"]
  for name,normal,percentile,bc in block:
    c = fit["coefficients"][int(name=="lnwage")]
    point,bias,se,lo,hi = normal.split()
    assert printed(c["estimate"],point)==(name=="const")
    assert printed(struct.unpack("f",struct.pack("f",c["estimate"]))[0],point)
    expected = [bias,se,lo,hi,*percentile.split(),*bc.split()]
    assert len(expected)==8
    actual = [c["bias"],c["standard_error"],*c["symmetric_interval"],
              *c["percentile_interval"],*c["bias_corrected_interval"]]
    assert not any(printed(a,b) for a,b in zip(actual,expected,strict=True))


def audit(events,screen,work,source,ref):
  raw,log = author(source)
  assert len(events)==19 and all(e["schema_version"]==1 and "error" not in e for e in events)
  assert events[8]["result_type"]=="TobitResult"
  check_tobit(events[8]["data"],ref)
  oracle = HERE.parents[1]/"crates/tabdat-stats/tests/fixtures/bootstrap/draws.py"
  spec = importlib.util.spec_from_file_location("indices",oracle)
  module = importlib.util.module_from_spec(spec)
  spec.loader.exec_module(module)
  indices = list(module.draws(10101,200,100))
  assert screen.count("IID pairs B = 100, seed = 10101.")==2
  assert screen.count("competing line through two observations")==2
  assert "Bootstrap samples with such rows = 60 of 100" in screen
  assert "Bootstrap samples with such rows = 0 of 100" in screen
  fits = []
  for i,name in [(11,"keep"),(14,"positive")]:
    assert events[i]["result_type"]=="CladResult"
    fits.append(events[i]["data"])
  errors = [check_fit(f,ref,key,indices) for f,key in zip(fits,("keep","positive"),strict=True)]
  logged(log,fits[1])
  for i in (9,10,12,13,15,16):
    assert events[i]["result_type"]=="PredictionResult"
    assert events[i]["data"]["dataset"]["row_count"]==200
  table = events[17]["data"]
  assert table["headers"]==["observations","keep_loss","positive_loss","zero_medians"]
  (n,a,b,z), = table["rows"]
  assert (n,z)==(200,41)
  close(a,fits[0]["fitted"]["absolute_loss"])
  close(b,fits[1]["fitted"]["absolute_loss"])
  assert events[18]["result_type"]=="ExportResult" and events[18]["data"]["path"]==OUTPUT
  original = [line.split() for line in raw.read_text().splitlines()]
  data = rows(work/OUTPUT)
  assert sorted(int(d["source_row"]) for d in data)==list(range(1,201))
  assert [float(d["lnwage"]) for d in data]==sorted(float(d["lnwage"]) for d in data)
  for f in fits:
    pair = f["better_pair_line"]
    on_line = [int(row["source_row"]) for row in data
               if abs(pair["intercept"]+pair["slope"]*float(row["lnwage"])-float(row["ycens"]))<1e-9]
    assert on_line==[135,40]
  for d,r in zip(data,rows(ref/"predictions.csv"),strict=True):
    assert list(d)==list(r) and len(d)==13
    for field,value in r.items():
      if value=="":
        assert field=="ytrunc" and d[field]==""
      else:
        close(d[field],value)
        if field.endswith(('_index','_median')):
          assert (float(d[field])>0)==(float(value)>0)
    for field,value in zip(list(d)[1:7],original[int(d["source_row"])-1],strict=True):
      assert printed(d[field],value)
  return max(errors)


def main(binary,source,reference):
  with tempfile.TemporaryDirectory() as directory:
    base = Path(directory)
    for mode in ("text","json"):
      work = base/mode
      work.mkdir()
      shutil.copyfile(HERE/"mma16_seed.csv",work/"mma16_seed.csv")
      output = subprocess.check_output([binary,"--"+mode,"-f",HERE/"clad.td"],cwd=work,text=True)
      if mode=="text":
        screen = output
        continue
      assert (base/"text"/OUTPUT).read_bytes()==(work/OUTPUT).read_bytes()
      error = audit(list(map(json.loads,output.splitlines())),screen,work,source,reference)
  print(f"Verified 14 LAD passes, 200 refits, 1,200 predictions. Maximum refit coefficient error {error:.3g}.")
  print("A competing line lowers both objectives. The 159-row sensitivity agrees with the printed")
  print("point estimates after single-precision storage. All 16 logged bootstrap fields differ.")


if __name__=="__main__":
  if len(sys.argv)!=4:
    raise SystemExit("usage: check_clad.py binary author_folder reference_folder")
  main(*(Path(p).resolve() for p in sys.argv[1:]))
