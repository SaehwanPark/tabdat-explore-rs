#!/usr/bin/env python3
"""Audit the eight named reports, two covariance blocks and historical precision."""
from decimal import Decimal
from pathlib import Path
import json
import math
import re
import shutil
import struct
import subprocess
import sys
import tempfile

from check_figure import HERE, author, printed, rows
from check_clad import SAMPLE, check_tobit, close

OUTPUT = "mma16_comparison_predictions.csv"
MODELS = "ols censols truncols censtobit probit heck2step heck2srobust heckman".split()


def numeric(actual,expected,key):
  close(actual,expected,probability=key=="p_value")


def linear(fits,ref):
  details = rows(ref/"linear_coefficients.csv")
  cov = rows(ref/"linear_covariance.csv")
  stats = rows(ref/"linear_statistics.csv")
  assert (len(details),len(cov),len(stats))==(12,30,5)
  for r in details:
    c = fits[r["model"]]["coefficients"][int(r["i"])-1]
    for field in INFERENCE[:4]:
      numeric(c[field],r[field],field)
  for r in cov:
    fit = fits[r["model"]]
    close(fit["covariance_matrix"][int(r["i"])-1][int(r["j"])-1],r["value"])
  for r in stats:
    name = r["model"]
    f = fits[name]
    assert f["estimator"]=="ols"
    assert f["covariance"]==("nonrobust" if name=="heck2step" else "robust")
    assert f["log_likelihood_convention"]=="gaussian_working_model_ml_variance_rss_over_n"
    for key in ("observation_count","df_residual","root_mse","log_likelihood","r_squared"):
      close(f[key],r[key])


def corrected(f,p,ref,selected):
  assert f["selection_sample"]==SAMPLE and f["selected_sample"]==selected
  assert f["estimator"]=="heckman" and f["method"]=="twostep" and f["converged"]
  assert f["covariance"]=="model_based_heckman_two_step_generated_regressor_correction"
  assert f["selection_covariance"]=="model_based_observed_probit_information"
  assert f["reference_distribution"]=="asymptotic_standard_normal"
  assert f["covariance_blocks"]=="separate_selection_and_augmented_outcome_no_cross_equation_inference"
  assert f["joint_log_likelihood"] is None and f["excluded_selection_predictors"]==[]
  assert f["selection_coefficients"]==p["coefficients"]
  assert f["selection_covariance_matrix"]==p["covariance_matrix"]
  assert f["selection_log_likelihood"]==p["log_likelihood"]
  assert p["observation_count"]==200 and p["event_count"]==130 and p["sample"]==SAMPLE
  assert p["covariance"]=="model_based_observed_information"
  expected = {(r["quantity"],int(r["i"]),int(r["j"])):r["value"]
              for r in rows(ref/"heckman_two_step.csv")}
  assert len(expected)==58
  for stage,prefix,size in [("outcome","",3),("selection","selection_",2)]:
    for i,c in enumerate(f[prefix+"coefficients"],1):
      for field in INFERENCE:
        numeric(c[field],expected[stage+"_"+field,i,0],field)
      for j in range(1,size+1):
        close(f[prefix+"covariance_matrix"][i-1][j-1],expected[stage+"_covariance",i,j])
  for key in ("selected_count","unselected_count","selection_log_likelihood","sigma","rho","outcome_sse"):
    close(f[key],expected[key,0,0])
  close(f["coefficients"][2]["value"],expected["mills_coefficient",0,0])


def snapshot(saved,f,selected):
  name = saved["name"]
  full = name not in ("truncols","heck2step","heck2srobust")
  assert saved["sample"]==(SAMPLE if full else selected)
  for key in ("observation_count","outcome","predictors","include_intercept","covariance",
              "covariance_matrix"):
    assert saved[key]==f[key],(name,key)
  names = [c["name"] for c in f["coefficients"]]
  assert saved["covariance_parameter_names"]==f.get("covariance_parameter_names",names)
  assert saved["observation_count"]==(200 if full else 130)
  for copy,live in zip(saved["coefficients"],f["coefficients"],strict=True):
    for key in ("name",*INFERENCE[:4]):
      assert copy[key]==live[key]
  assert saved["estimator"]==("heckman_two_step" if name=="heckman" else f["estimator"])
  if f["estimator"]=="ols":
    assert saved["reference_distribution"]=="student_t"
    assert saved["inference_degrees_of_freedom"]==f["df_residual"]
    for key in ("root_mse","r_squared","df_residual","log_likelihood_convention"):
      assert saved[key]==f[key]
  else:
    assert saved["reference_distribution"]=="asymptotic_standard_normal"
    assert saved["inference_degrees_of_freedom"] is None and saved["df_residual"] is None
  if name=="censtobit":
    assert saved["log_likelihood_convention"]==f["log_likelihood_convention"]
    assert saved["limited_outcome"]==dict(method="tobit",left_censored_count=70,
      uncensored_count=130,lower_limit=0,scale=f["scale"])
  elif name=="heckman":
    assert saved["log_likelihood_convention"] is None
    spec = saved["limited_outcome"]
    assert spec["method"]=="heckman_two_step"
    for key in ("selected_sample","selection_outcome","selection_predictors","selection_coefficients",
                "selection_covariance","selection_covariance_matrix","selection_covariance_parameter_names",
                "selection_log_likelihood","selected_count","unselected_count","sigma","rho",
                "excluded_selection_predictors"):
      assert spec[key]==f[key]
  else:
    assert "limited_outcome" not in saved
  assert saved["log_likelihood"]==f.get("log_likelihood")


INFERENCE = ["value","standard_error","statistic","p_value","confidence_lower","confidence_upper"]



def compatible(row,q):
  # Keep the entire rounding cell around each printed b, SE and endpoint.
  # For a common half-width w all three intervals for b must intersect:
  # b, lower+w and upper-w. Pairwise overlap is sufficient in one dimension.
  def bounds(token):
    value = Decimal(token)
    radius = Decimal(5).scaleb(value.as_tuple().exponent-1)
    return float(value-radius),float(value+radius)
  (b0,b1),(s0,s1),(l0,l1),(u0,u1) = [bounds(row[i]) for i in (0,1,4,5)]
  low = max(q*s0,b0-l1,u0-b1,(u0-l1)/2)
  high = min(q*s1,b1-l0,u1-b0,(u1-l0)/2)
  return low<=high


def logged(fits,ref,log):
  # Numbering below is the coefficient order in each native result.
  # The two probit commands have identical inputs and output.
  parts = log.split(". regress ystar lnwage, robust\n")[1].split(". estimates table ols ")[0]
  reference = rows(ref/"linear_coefficients.csv")
  alternative = rows(ref/"probe_coefficients.csv")
  probe_differences = []
  failures = []
  order = [
    ("ols",(2,1)),("censols",(2,1)),("truncols",(2,1)),("censtobit",(2,1)),
    ("probit",(2,1)),("probit",(2,1)),("heck2step",(2,3,1)),("heck2srobust",(2,3,1)),
    ("heckman",(2,1)),("probit",(2,1)),("heckman",(3,)),
  ]
  locations = [(name,i) for name,indices in order for i in indices]
  details = re.findall(r"(?m)^ +(lnwage|_cons|invmills|lambda) \| +(.+)$",parts)
  details = [(k,s.split()) for k,s in details if len(s.split())==6]
  def find(table,name,i):
    return next((row for row in table if row["model"]==name and int(row["i"])==i),{})
  for (name,i),(term,tokens) in zip(locations,details,strict=True):
    c = fits[name]["coefficients"][i-1]
    assert term=={"intercept":"_cons","mills_coefficient":"lambda"}.get(c["name"],c["name"])
    # The OLS result supplies b, SE, t and p. The matching R t interval is
    # separately checked against the log, outside those native fields.
    other = find(alternative,name,i)
    for key,token in zip(INFERENCE,tokens,strict=True):
      if key not in c:
        assert key.startswith("confidence_")
        value = find(reference,name,i)[key]
      else:
        value = c[key]
      if not printed(value,token):
        failures.append((name,i,key,token))
      if name!="censtobit" and not printed(other.get(key,value),token):
        probe_differences.append((name,i,key))
  printed_tobit = [tokens for (name,_),(_,tokens) in zip(locations,details,strict=True) if name=="censtobit"]
  crit = rows(ref/"critical_values.csv")
  assert len(printed_tobit)==2 and [r["df"] for r in crit]==["198","199","200","Inf"]
  assert [r["df"] for r in crit if all(compatible(t,float(r["critical"])) for t in printed_tobit)]==["199"]
  scale = fits["censtobit"]["scale"]
  a,b = re.search(r"(?m)^ +_se \| +(\S+) +(\S+)",parts).groups()
  for field,token in [("value",a),("standard_error",b)]:
    if not printed(scale[field],token):
      failures.append(("censtobit",3,field,token))
  scale_probe, = rows(ref/"probe_scale.csv")
  extra = re.search(r"rho \| +(\S+)\n +sigma \| +(\S+)\n +lambda \| +(\S+) +(\S+)",parts).groups()
  manual = fits["heckman"]
  c = manual["coefficients"][2]
  for key,value,token,probe in zip(["rho","sigma","value","standard_error"],
        [manual["rho"],manual["sigma"],c["value"],c["standard_error"]],extra,
        [scale_probe["rho"],scale_probe["sigma"],scale_probe["mills"],
         find(alternative,"heckman",3)["standard_error"]],strict=True):
    if not printed(value,token):
      failures.append(("heckman",3,key,token))
    assert printed(probe,token)
  traces = re.findall(r"(?m)^Iteration \d+: +log likelihood = +(-[\d.]+)",parts)
  assert len(traces)==8
  for row,token in zip(rows(ref/"probe_ll.csv")*2,traces,strict=True):
    assert printed(row["log_likelihood"],token)
  assert len(details)==23 and len(failures)==40
  assert sum(k=="censtobit" for k,i,name,token in failures)==6
  assert sum(k=="probit" for k,i,name,token in failures)==18
  assert sum(k=="heckman" for k,i,name,token in failures)==11
  assert probe_differences==[("ols",2,"confidence_lower"),("heck2srobust",2,"confidence_lower")]
  assert compact(fits,log)==(81,4)



TABLES = [("ols","censols","truncols"),("censtobit","probit"),
          ("heck2step","heck2srobust"),("heckman",)]


def compact(fits,log):
  panels = log.split(". estimates table ")[1:]
  available = missing = 0
  specifications = [
    [("lnwage",1),("_cons",0)],
    [("lnwage",1),("_se","sigma"),("_cons",0)],
    [("lnwage",1),("invmills",2),("_cons",0)],
    [("lnwage",1),("_cons",0),("lnwage","select1"),("_cons","select0"),("lambda",2)],
  ]
  for names,spec,panel in zip(TABLES,specifications,panels,strict=True):
    assert panel.startswith(" ".join(names)+",")
    lines = [line.split("|",1) for line in panel.split("legend:")[0].splitlines() if "|" in line]
    assert len(lines)==len(spec)*3+3+(4 if names==("heckman",) else 0)
    lines = iter((tag.strip(),fields) for tag,fields in lines if tag.strip() not in
                 ("Variable","ytrunc","select","mills","Statistics"))
    def get(name,key,field):
      model = fits[name]
      if key in ("observation_count","log_likelihood"):
        return model.get(key)
      if key=="sigma":
        if name=="probit":
          return None
        scale = model["scale"]
        if field=="statistic":
          # Only a descriptive ratio. No test of a zero positive scale.
          return scale["value"]/scale["standard_error"]
        return scale[field]
      if type(key)==str and key.startswith("select"):
        return model["selection_coefficients"][int(key[-1])][field]
      return model["coefficients"][key][field]
    for term,key in spec+[("N","observation_count"),("ll","log_likelihood")]:
      for index,field in enumerate(["value"] if term in ("N","ll") else INFERENCE[:3]):
        label,line = next(lines)
        assert label==(term if index==0 else "")
        # The source gives every named column 13 characters.
        tokens = [line[i*13:(i+1)*13].strip() for i in range(len(names))]
        assert not line[13*len(names):].strip()
        for name,token in zip(names,tokens,strict=True):
          actual = get(name,key,field)
          if actual is None:
            assert not token
            missing += 1
          else:
            assert token and printed(actual,token),(name,term,field,actual,token)
            available += 1
    assert next(lines,None) is None
  return available,missing



def prediction_table(data,ref,raw):
  original = [line.split() for line in raw.read_text().splitlines()]
  assert sorted(int(d["source_row"]) for d in data)==list(range(1,201))
  assert [float(d["lnwage"]) for d in data]==sorted(float(d["lnwage"]) for d in data)
  assert len(data[0])==20
  for d,r in zip(data,rows(ref/"predictions.csv"),strict=True):
    assert list(d)==list(r)
    for field,value in r.items():
      if value=="":
        assert field=="ytrunc" and d[field]==""
      elif field in ("probity","invmills"):
        rebuilt = struct.unpack("f",struct.pack("f",float(value)))[0]
        assert rebuilt==float(d[field])
      else:
        close(d[field],value)
    for field,value in zip(list(d)[1:7],original[int(d["source_row"])-1],strict=True):
      assert printed(d[field],value)
  selected = [i for i,row in enumerate(data) if row["dy"]=="1"]
  assert len(selected)==130
  return dict(SAMPLE,dropped_observations=70,retained_indices=selected)


def diagnostics(events,ref,log):
  summaries = events[26]["data"]["rows"]
  part = log.split(". summarize dy probity invmills")[1].split(". regress ytrunc")[0]
  for actual,gold in zip(summaries,rows(ref/"summaries.csv"),strict=True):
    label = gold["variable"]
    assert actual["variable"]==label
    tokens = re.search(r"(?m)^ +"+label+r" \| +(.+)$",part)[1].split()
    for field,token in zip(("count","mean","std_dev","minimum","maximum"),tokens,strict=True):
      close(actual[field],gold[field])
      assert printed(actual[field],token),(label,field,actual[field],token)
  for i,gold in zip([29,39],rows(ref/"correlations.csv"),strict=True):
    table = events[i]["data"]
    assert table["headers"]==["observations","log_wage_correlation"]
    (n,correlation), = table["rows"]
    assert n==200
    close(correlation,gold["correlation"])
    label = gold["variable"]
    part = log.split(". correlate lnwage "+label)[1]
    token = re.search(r"(?m)^ +"+label+r" \| +(\S+) +1\.0000",part)[1]
    assert printed(correlation,token)


def audit(events,screen,data,source,ref):
  raw,log = author(source)
  selected = prediction_table(data,ref,raw)
  assert len(events)==45 and all(e["schema_version"]==1 and "error" not in e for e in events)
  assert events[-1]["result_type"]=="ExportResult" and events[-1]["data"]["path"]==OUTPUT
  assert screen.count("Stored fit comparison")==4
  for token in ("Select lnwage standard error\t0.187009","Selected rows\t130",
                "Tobit sigma / SE (descriptive)\t15.159461\tNA","Selection exclusions\tnone",
                "Log likelihood (descriptive)\tNA","mills_coefficient standard error\t760.501135"):
    assert token in screen
  assert events[20]==events[23]
  fits = {}
  for j,(name,i) in enumerate(zip(MODELS,(8,11,14,17,20,27,30,32),strict=True),1):
    f = events[i]["data"]
    fits[name] = f
    assert events[i+1]["result_type"]=="EstimateStoreResult"
    assert events[i+1]["data"]==dict(name=name,stored_count=j,
      estimator="heckman_two_step" if name=="heckman" else f["estimator"])
  linear(fits,ref)
  check_tobit(fits["censtobit"],ref)
  corrected(fits["heckman"],fits["probit"],ref,selected)
  for event,names in zip(events[40:44],TABLES,strict=True):
    assert event["result_type"]=="EstimateTableResult"
    table = event["data"]
    assert tuple(m["name"] for m in table["models"])==names
    assert table["parameter_names"]==[c["name"] for c in fits[names[0]]["coefficients"]]
    for m in table["models"]:
      snapshot(m,fits[m["name"]],selected)
  diagnostics(events,ref,log)
  logged(fits,ref,log)



def main(binary,source,ref):
  with tempfile.TemporaryDirectory() as directory:
    base = Path(directory)
    for mode in ("text","json"):
      work = base/mode
      work.mkdir()
      shutil.copyfile(HERE/"mma16_seed.csv",work/"mma16_seed.csv")
      output = subprocess.check_output([binary,"--"+mode,"-f",HERE/"comparisons.td"],cwd=work,text=True)
      if mode=="text":
        screen = output
        continue
      assert (base/"text"/OUTPUT).read_bytes()==(work/OUTPUT).read_bytes()
      audit(list(map(json.loads,output.splitlines())),screen,rows(work/OUTPUT),source,ref)
  print("Verified eight reports, four tables, 2,600 predicted or generated cells and 17 diagnostics.")
  print("Compact log agrees on 81 numbers and four blanks. Detailed checks agree on 104 of 144.")
  print("Prior information and one extra probit step explain the corrected selection display.")
  print("Six Tobit differences and two OLS interval rounding differences remain in that probe.")


if __name__=="__main__":
  if len(sys.argv)!=4:
    raise SystemExit("usage: check_comparisons.py binary author_folder reference_folder")
  main(*(Path(p).resolve() for p in sys.argv[1:]))
