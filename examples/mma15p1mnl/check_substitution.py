"""Compare scaled conditional derivatives, short steps and full changes."""
import csv
from collections import defaultdict
import hashlib
import json
import math
from pathlib import Path
import re
import subprocess
import sys
import tempfile

if not __debug__ or len(sys.argv) != 3:
  raise SystemExit("Usage: python3 check_substitution.py source-directory result-directory (without -O)")
src, work = (Path(s).resolve() for s in sys.argv[1:])
for filename,digest in [
    ("Nldata.asc","1fb6f7d5abaf790d4df2c6a13a499ca42c0db4f950d941ba92565c30b4ab6c22"),
    ("mma15p1mnl.do","6c68bc3c8b969d6ee77781251044e9f5a659ea01b295fb92c1ea4cfd7f144579"),
    ("mma15p1mnl.txt","f1a9f8edaf0cac9359cfedfd262bc640a79132abfb5194c4b799dc0c8e628247")]:
  assert hashlib.sha256((src/filename).read_bytes()).hexdigest()==digest, filename

attrs = ("price100","catch_rate")
levels = range(1,5)
mult = (100,1)
errors = defaultdict(list)


def read(file):
  with file.open(newline="") as stream:
    return list(csv.DictReader(stream))


def near(x,y,name,abs_tol=1e-10,rel_tol=1e-10):
  x,y = float(x),float(y)
  assert math.isfinite(x) and math.isfinite(y)
  assert math.isclose(x,y,rel_tol=rel_tol,abs_tol=abs_tol), (name,x,y)
  errors[name].append(abs(x-y))


def effect(actual, expected, field, scale, margin):
  if field not in ("statistic","p_value"):
    expected *= scale
  if field == "p_value":
    near(actual,expected,"tail",0,2e-6 if margin else 1e-9)
  elif margin:
    near(actual,expected,"effect_"+field,2e-10,2e-8)
  else:
    near(actual,expected,"fit")


wide = read(work/"Nldata.csv")
tokens = (src/"Nldata.asc").read_text().split()
assert len(wide)==1182 and len(tokens)==1182*16
for i,row in enumerate(wide):
  assert list(row.values()) == [str(i+1),*tokens[16*i:16*(i+1)]]

events = list(map(json.loads,(work/"results.jsonl").read_text().splitlines()))
assert len(events)==18 and all(e["schema_version"]==1 and "error" not in e for e in events)
fit, ame = (events[i]["data"] for i in (5,6))
assert [e["result_type"] for e in events].count("PredictionResult")==3
assert fit["predictors"]==list(attrs) and fit["alternative_levels"]==list(levels)
assert fit["converged"] and fit["sample"]["retained_indices"]==list(range(4728))
assert fit["chosen_counts"]==[134,178,418,452] and fit["independent_unit"]=="choice_set"
assert fit["covariance"]==ame["covariance"]=="model_based_joint_conditional_fisher_information"
assert fit["covariance_correction"]==ame["covariance_correction"]==1
assert fit["reference_distribution"]==ame["reference_distribution"]=="asymptotic_standard_normal"
assert fit["confidence_level"]==ame["confidence_level"]==95.0
assert ame["sample"]=="retained_choice_sets" and ame["choice_set_count"]==1182
assert ame["uncertainty"]=="conditional_on_observed_design_delta_method"
assert ame["effect"]=="average_alternative_specific_continuous_derivative"

with tempfile.TemporaryDirectory() as tmp:
  ref = Path(tmp)
  with (ref/"fit.csv").open("w") as f:
    subprocess.run(["Rscript",Path(__file__).with_name("reference_clogit.R"),work/"Nldata.csv",
                    ref/"predict.csv",ref/"margins.csv"],stdout=f,check=True)
  preds = read(ref/"predict.csv")
  margins = read(ref/"margins.csv")
  controls = read(ref/"fit.csv")

beta = {}
for r in controls:
  key,i,j,v = r["quantity"],int(r["i"]),int(r["j"]),float(r["value"])
  if key.startswith("coefficient_"):
    col = key.removeprefix("coefficient_")
    if col=="value":
      beta[attrs[i]]=v*mult[i]
    assert fit["coefficients"][i]["name"]==attrs[i]
    effect(fit["coefficients"][i][col],v,col,mult[i],False)
  elif key=="covariance":
    near(fit["covariance_matrix"][i][j],v*mult[i]*mult[j],"fit")
  elif key=="likelihood_ratio_p_value":
    near(fit[key],v,"tail",0,1e-9)
  elif key not in ("price_contrast","catch_contrast","mean_probability"):
    near(fit[key],v,"fit")
assert len(controls)==61
deriv = {}
for row,r in zip(ame["effects"],margins,strict=True):
  a = ("p","q").index(r["attribute"])
  j,k = int(r["outcome_alternative"]),int(r["changed_alternative"])
  est = row["estimate"]
  assert (est["name"],row["outcome_alternative"],row["changed_alternative"])==(attrs[a],j,k)
  for col in ("value","standard_error","statistic","p_value","confidence_lower","confidence_upper"):
    effect(est[col],float(r[col]),col,mult[a],True)
  deriv[attrs[a],j,k]=est["value"]
assert len(deriv)==32
for attr in attrs:
  for j in levels:
    assert abs(sum(deriv[attr,j,k] for k in levels))<1e-12
    for k in levels:
      assert abs(deriv[attr,j,k]-deriv[attr,k,j])<1e-12

base = read(work/"fishing_base.csv")
assert len(base)==len(preds)==4728
for i,(r,t) in enumerate(zip(base,preds)):
  person,j = divmod(i,4)
  assert int(r["id"])==int(t["id"])==person+1
  assert int(r["alternative"])==int(t["alternative"])==j+1
  assert float(r["mode"])==float(wide[person]["mode"])
  assert float(r["chosen"])==float(t["chosen"])==(float(r["mode"])==j+1)
  assert float(r["price100"])==float(t["p"])/100 and float(r["catch_rate"])==float(t["q"])
  near(r["baseline"],t["pr"],"probability",1e-13,1e-10)

moves = read(work/"fishing_changes.csv")
assert len(moves)==37824
samples = defaultdict(list)
for i,r in enumerate(moves):
  scenario,index = divmod(i,4)
  person,cell = divmod(scenario,8)
  a,m = divmod(cell,4)
  attr,j,k = attrs[a],index+1,m+1
  assert int(r["source_row"])==person+1 and int(r["id"])==scenario+1
  assert (r["attribute"],int(r["alternative"]),int(r["changed"]))==(attr,j,k)
  b = base[4*person+index]
  h = (0.01,0.001)[a]
  assert float(r["step"])==h and float(r["baseline"])==float(b["baseline"])
  for name,old in zip(attrs,("old_price","old_catch")):
    assert float(r[old])==float(b[name])
    assert float(r[name])==float(b[name])+(attr==name and j==k)
  t = preds[4*person+index]
  small = float(t[("p_price","p_catch")[a]+str(k)])
  orig = float(t["pr"])
  # Changing one option multiplies just its odds by exp(beta * step).
  p_k = float(preds[4*person+m]["pr"])
  full = orig*(math.exp(beta[attr]) if j==k else 1)/(1+p_k*math.expm1(beta[attr]))
  for field,y in [("small_step",small),("full_step",full)]:
    assert 0<float(r[field])<1
    near(r[field],y,"probability",1e-13,1e-10)
  samples[attr,j,k].append((orig,(small-orig)/h,full-orig))
  if j==4:
    for field in ("small_step","full_step"):
      assert abs(math.fsum(float(x[field]) for x in moves[i-3:i+1])-1)<1e-12

table = read(work/"fishing_substitution.csv")
assert len(table)==32
preview = events[16]["data"]
assert list(table[0])==preview["columns"]
forward, change = {},{}
for i,(r,row) in enumerate(zip(table,preview["rows"],strict=True)):
  key = (r["attribute"],int(r["outcome"]),int(r["changed"]))
  assert key==(attrs[i//16],i//4%4+1,i%4+1)
  assert len(samples[key])==1182
  obs = list(map(float,list(r.values())[3:]))
  assert list(key)+obs==row
  for x,values in zip(obs,zip(*samples[key])):
    near(x,math.fsum(values)/1182,"mean",1e-11,1e-10)
  forward[key],change[key] = obs[1:]
for a in attrs:
  for k in levels:
    for data in (forward,change):
      assert abs(sum(data[a,j,k] for j in levels))<1e-11

log = (src/"mma15p1mnl.txt").read_text(encoding="latin1")
entries = re.findall(r"^\s*me([pq])([1-4])\s+\|\s+1182\s+([.\d-]+)",log,re.M)
assert len(entries)==32
keys = [(a,j,k) for j in levels for a in attrs for k in levels]
for key,(variable,k,shown) in zip(keys,entries):
  assert attrs[("p","q").index(variable)]==key[0] and int(k)==key[2]
  near(forward[key],shown,"log",2e-6,0)

# Table 15.3 has one asymmetric price cell. Reconstruct its original
# fingerprint in print order (one signed decimal with leading zero per LF).
exception = ("price100",3,1)
assert round(deriv[exception],3)==0.085
printed = {key:0.080 if key==exception else round(deriv[key],3) for key in keys}
text = "".join(f"{printed[key]:.3f}\n" for key in keys)
assert hashlib.sha256(text.encode()).hexdigest()==(
  "9607e4c28d5d8e230ae7e75ff81c4b62fa9f43786ab798bd94e90e08b7432622")
counts = [sum(round(d[key],3)==printed[key] for key in keys) for d in (deriv,forward,change)]
assert counts==[31,24,0]
print("Rounded matches for derivatives, short-step rates and full changes",counts)
print("Price effect on private boat for a beach price increase",deriv[exception],"vs 0.080 in print")
print(f"{sum(map(len,errors.values())):,} checks, {len(errors['probability']):,} probabilities")
print({k:f"{max(v):.3g}" for k,v in errors.items()})
