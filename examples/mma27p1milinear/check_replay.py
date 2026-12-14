"""Validate all eight Chapter 27 generator outputs and all 24 comparison fits."""
import csv
from collections import defaultdict
import hashlib
import json
import math
from pathlib import Path
import re
from statistics import NormalDist
import struct
import subprocess
import sys
import tempfile

from verify_cases import CASES

if not __debug__ or len(sys.argv)!=3:
  raise SystemExit("Usage: python3 -B check_replay.py source-directory result-directory (without -O)")
source, work = (Path(p).resolve() for p in sys.argv[1:])
errors = defaultdict(list)


def read(file):
  with file.open(newline="") as stream:
    return list(csv.DictReader(stream))


def pinned(name, sha):
  raw = (source/name).read_bytes()
  assert hashlib.sha256(raw).hexdigest()==sha, name
  return raw.decode("latin1").replace("\r","")


def singles(x):
  return struct.unpack("f",struct.pack("f",x))[0]


def stream(seed,n):
  # Integer implementation of the four recurrences, modulo 2^32.
  x,y,z,w = seed,521288629,362436069,2262615
  base = 2**32
  for i in range(100+n):
    x = (69069*x+1234567)%base
    y ^= (y*8192)%base
    y ^= y//131072
    y ^= (y*32)%base
    z = 65184*(z%65536)+z//65536
    w = 63663*(w%65536)+w//65536
    if i>=100:
      yield ((x+y+z+65536*w)%base)/base


def replay():
  uniforms = list(stream(123,6000))
  linear = list(stream(1234,4000))
  norm = NormalDist().inv_cdf
  for case,rho in enumerate([0.64,0.64,0.36,0.36],1):
    observed = 900 if case%2 else 750
    masks = []
    for values,start in [(linear,1000),(linear,3000),(uniforms,3000),(uniforms,5000)]:
      ranks = sorted(range(1000),key=lambda i:values[start+i])
      masks.append(set(ranks[observed:]))
    rows = []
    for i in range(1000):
      a,b = singles(norm(uniforms[i])),singles(norm(uniforms[1000+i]))
      x2 = singles(rho*a+math.sqrt(1-rho*rho)*b)
      u = singles(math.sqrt(10)*singles(norm(linear[i])))
      p = uniforms[2000+i]
      v = singles(math.pi/math.sqrt(3)*math.log(p/(1-p)))
      y = singles(a+x2+u+1)
      event = int(singles(a+x2+v+1)<=0)
      row = [case,i+1,rho,observed,a,x2,u,v,y,event]
      row.extend(None if i in mask else x for mask,x in zip(masks,(a,x2,a,x2)))
      rows.append(row)
    for col in range(10,14):
      fill = singles(math.fsum(r[col] for r in rows if r[col] is not None)/observed)
      for row in rows:
        row.append(fill if row[col] is None else row[col])
    yield from rows


def token(x):
  if not x:
    return "0"
  digits = 7 if abs(x)<1 else 6 if abs(x)<10 else 5
  return f"{x:.{digits}f}".rstrip("0").rstrip(".").replace("-0.","-.").lstrip("0")


def check_design():
  seeds = read(work/"replay_seeds.csv")
  assert sorted(int(r["seed"]) for r in seeds)==[123,1234]
  design = read(work/"replay_designs.csv")
  assert len(design)==4000
  assert list(design[0])==("case_id source_row rho observed x1 x2 u_linear u_logit y event "
    "linear_x1 linear_x2 logit_x1 logit_x2 linear_fill1 linear_fill2 logit_fill1 logit_fill2").split()
  for r,expected in zip(design,replay(),strict=True):
    for (name,actual),value in zip(r.items(),expected,strict=True):
      assert (None if actual=="" else float(actual))==value, (r["case_id"],r["source_row"],name,actual,value)
  for name,(digest,missing,both,events) in CASES.items():
    raw = pinned("mma27"+name+".asc",digest)
    i = int(name[-1])-1
    family = name[:-1]
    subset = design[1000*i:1000*(i+1)]
    keys = ["y" if family=="linear" else "event",family+"_x1",family+"_x2"]
    for row,line in zip(subset,raw.splitlines(),strict=True):
      actual = ["." if row[k]=="" else token(float(row[k])) for k in keys]
      assert actual==line.split(),(name,row["source_row"],actual,line)
    assert all(sum(not row[key] for row in subset)==missing for key in keys[1:])
    assert sum(not row[keys[1]] and not row[keys[2]] for row in subset)==both
    if events is not None:
      assert sum(int(row["event"]) for row in subset)==events
  print("72,000 replay fields and 24,000 ASCII tokens exact across all eight cases")
  return design


def controls():
  with tempfile.TemporaryDirectory() as tmp:
    ref = Path(tmp)
    subprocess.run(["Rscript",Path(__file__).with_name("replay_reference.R"),
                    work/"replay_designs.csv",ref],check=True)
    fits = defaultdict(list)
    predicted = defaultdict(dict)
    traces = defaultdict(list)
    for r in read(ref/"fits.csv"):
      fits[r["case"]].append(r)
    for r in read(ref/"predictions.csv"):
      predicted[r["case"]][int(r["source_row"])-1]=float(r["mu"])
    for r in read(ref/"traces.csv"):
      traces[r["case"],int(r["iteration"])].append(r)
  assert len(fits)==len(predicted)==24 and len(traces)==72
  return fits,predicted,traces


def near(x,y,name):
  x,y = float(x),float(y)
  assert math.isfinite(x) and math.isfinite(y)
  diff = abs(x-y)
  assert diff <= 1e-10+1e-11*abs(y), (name,x,y)
  if name=="p_value" and y>0:
    assert abs(x/y-1)<1e-8, (name,x,y)
  errors[name].append(diff)


def same_rounding(actual,shown):
  return round(float(actual),len(shown.partition(".")[2]))==float(shown)


def log_values(text):
  blocks = re.split(r"^Column [123]:.*$",text,flags=re.M)[1:]
  assert len(blocks)==12
  for i,block in enumerate(blocks):
    n = int(re.search(r"Number of obs\s+=\s*(\d+)",block)[1])
    entries = re.findall(r"^\s*(x[12]\w*|_cons)\s*\|\s+((?:[.\d-]+[ ]+){5}[.\d-]+)\s*$",block,re.M)
    assert len(entries)==3
    suffix = ("","missing","meanimpute")[i%3]
    assert [key for key,_ in entries]==["x1"+suffix,"x2"+suffix,"_cons"]
    quality = float(re.search(r"(?:R-squared|Pseudo R2)\s+=\s+([\d.]+)",block)[1])
    path = re.findall(r"Iteration \d+:\s+log likelihood =\s+([-\d.]+)",block)
    yield n,quality,[s.split() for _,s in entries[-1:]+entries[:2]],path


def compare(design):
  fits,predicted,traces = controls()
  events = [json.loads(s) for s in (work/"results.jsonl").read_text().splitlines()]
  assert len(events)==150 and all(e["schema_version"]==1 and "error" not in e for e in events)
  e = [r["data"] for r in events]
  assert e[8]["rows"]==[[1,"0.64",100,812,813,394],[2,"0.64",250,564,572,394],
                        [3,"0.36",100,812,813,395],[4,"0.36",250,564,572,395]]
  pinned("mma27p1milinear.do","a63147ba522aff17d0b724554211cd109f251a4f1595bdd5fe7f4d923b374478")
  pinned("mma27p3milogit.do","9cd7cd1e7fdab88297611a9d9a9a808634836eab31b60934447e26a18c8e6c76")
  historical = [
    list(log_values(pinned("mma27p1milinear.txt","5896a37748f219d62d9471a86b4a84dcb7d8bf65a67c2b423f2156de969d1186"))),
    list(log_values(pinned("mma27p3milogit.txt","f0ad6bb6f5edb462cad93e5796d55a77ffcc98fa935e871b50d7c45823a20cc0")))]
  diffs = defaultdict(int)
  ll_count = 0
  for i in range(4):
    off = 35*i
    assert e[off+12]["rows"]==[[i+1]]
    rows = read(work/f"replay_case{i+1}.csv")
    assert len(rows)==1000
    for pos,row in enumerate(rows):
      assert list(row.items())[:18]==list(design[1000*i+pos].items())
    for binary,family in enumerate(("linear","logit")):
      estimator = ("ols","logit")[binary]
      quality = ("r_squared","mcfadden_r_squared")[binary]
      reports = e[off+(42 if binary else 31)]["models"]
      assert len(reports)==3 and e[off+(43 if binary else 32)]["stored_count"]==0
      for k,model in enumerate(("full","observed","filled")):
        case = f"{i+1}_{family}_{model}"
        index = off+(33+3*k if binary else 13+6*k)
        fit = e[index]
        kept = list(predicted[case])
        stored = reports[k]
        name = model+"_"+estimator
        n,q,printed,path = historical[binary][3*i+k]
        assert n==len(kept)==fit["observation_count"]==stored["observation_count"]
        assert stored["sample"]["retained_indices"]==kept
        assert stored["sample"]["total_observations"]==1000
        assert stored["name"]==e[index+1]["name"]==name
        assert fit["estimator"]==stored["estimator"]==estimator
        for field in ("covariance","covariance_matrix","predictors","outcome","log_likelihood",quality):
          assert stored[field]==fit[field]
        assert fit["covariance"]==("model_based_fisher_information" if binary else "nonrobust")
        if binary:
          assert fit["converged"] and fit["sample"]["retained_indices"]==kept
          assert fit["reference_distribution"]==stored["reference_distribution"]=="asymptotic_standard_normal"
          assert fit["event_count"]==sum(int(rows[m]["event"]) for m in kept)
          assert len(path) in (4,5)
          for step,ll in enumerate(path):
            assert same_rounding(traces[case,step][0]["ll"],ll)
            ll_count+=1
        else:
          assert fit["df_residual"]==stored["inference_degrees_of_freedom"]==n-3
          assert stored["reference_distribution"]=="student_t"
        expected = fits[case]
        assert len(expected)==len(fit["coefficients"])==len(stored["coefficients"])==3
        near(fit["log_likelihood"],expected[0]["ll"],"ll")
        near(fit[quality],expected[0]["quality"],quality)
        assert round(fit[quality],4)==q
        for j,(coef,r) in enumerate(zip(fit["coefficients"],expected)):
          assert int(r["term"])==j
          for key,v in stored["coefficients"][j].items():
            assert coef[key]==v
          for axis in range(3):
            near(fit["covariance_matrix"][j][axis],r[f"v{axis+1}"],"covariance")
          fields = ["value","standard_error","statistic","p_value","lower","upper"]
          actual = [coef[f] for f in fields[:4]]
          if binary:
            actual += [coef["confidence_lower"],coef["confidence_upper"]]
          else:
            interval = e[index+2+j]
            assert interval["label"]==coef["name"] and interval["df_residual"]==n-3
            assert interval["ci_level"]==95 and interval["estimate"]==coef["value"]
            actual += [interval["ci_lower"],interval["ci_upper"]]
          for key,x,shown in zip(fields,actual,printed[j],strict=True):
            near(x,r[key],key)
            if not same_rounding(x,shown):
              diffs[i+1,family,key]+=1
            legacy = traces[case,len(path)-1][j][key] if binary else x
            assert same_rounding(legacy,shown),(case,j,key,legacy,shown)
        column = name+("_pr" if binary else "_mean")
        for pos,row in enumerate(rows):
          if pos in predicted[case]:
            near(row[column],predicted[case][pos],"prediction")
          else:
            assert row[column]==""
  assert sum(diffs.values())==52 and all(i>2 and f=="logit" and key in
      ("standard_error","lower","upper") for i,f,key in diffs)
  assert len(errors["prediction"])==21522
  print(f"24 fits, {sum(map(len,errors.values())):,} independent R checks with "
        f"{len(errors['prediction']):,} predictions, {ll_count} historical iterations")
  print("All 432 log fields reproduced with the separate historical reference")
  print("Final Fisher differences from the log",dict(diffs))
  print("Max absolute errors",{k:f"{max(v):.3g}" for k,v in errors.items()})


compare(check_design())
