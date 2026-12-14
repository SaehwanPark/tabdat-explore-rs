#!/usr/bin/env python3
"""Verify the schooling comparison from the original fixed-width data and log."""
from decimal import Decimal
from pathlib import Path
import csv
import hashlib
import json
import math
import re
import shutil
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
FILES = {
  "DATA66.dat":"a3fc1600cee50ccf565128118b4f901d03b07c46fb471a9c08464250eb39486a",
  "DATA66.dct":"600912c801d7e05489fd8651bd2659243a8a74b243b907bd56de8a07b8582988",
  "mma04p4ivweak.do":"852cb50bab5c669e5f8b13eda73c7f0462ccf339d9402c6c67f11c1106c02324",
  "mma04p4ivweak.txt":"0f2aa012bf4bb505f2fc903324f1db663a4d8990c20d546ce163d48265c4a957",
}
FITS = [(3,"ols"),(8,"olshet"),(6,"iv"),(10,"ivhet"),(13,"restricted"),
        (14,"grade76"),(17,"exp76"),(20,"expsq76"),(23,"raw"),(26,"projected")]
N = 3010


def read(path):
  with path.open(newline="") as source:
    return list(csv.DictReader(source))


def near(a,b,atol=1e-11,rtol=1e-12):
  x,y = float(a),float(b)
  assert math.isfinite(x) and math.isfinite(y) and abs(x-y)<=atol+rtol*abs(y), (x,y)


def run(work,binary,mode):
  folder = work/mode
  folder.mkdir()
  shutil.copyfile(work/"DATA66.csv",folder/"DATA66.csv")
  output = subprocess.check_output([binary,"--"+mode,"-f",HERE/"table_4_5.td"],cwd=folder,text=True)
  return output,folder/"school_stages.csv"


def check_data(raw,rows,ref):
  assert len(raw)==5225 and len(rows)==N
  assert sum(x["nlsflt"]=="1" for x in raw)==5139
  for i,(r,s) in enumerate(zip(raw,ref("extracted"),strict=True),1):
    assert len(r)==34 and int(s["source_position"])==i and set(s)==set(r)|{"source_position"}
    for name,x in r.items():
      assert (x=="")== (s[name]==""), (i,name)
      if x:
        assert float(x)==float(s[name]), (i,name,x,s[name])
  for r,s in zip(rows,ref("stages"),strict=True):
    assert set(r)==set(s) and len(r)==45 and r["source_position"]==s["source_position"]
    for name,x in r.items():
      if name.endswith("_full") or name.endswith("_partial"):
        near(x,s[name],2e-10,0)
      else:
        near(x,s[name],1e-14,1e-14)


def check_fits(d,ref):
  models = d[12]["models"]
  assert [m["name"] for m in models]==["ols","olshet","iv","ivhet"]
  assert d[12]["parameter_names"]==d[3]["covariance_parameter_names"]
  counts = [0,0]
  for (i,key) in FITS:
    fit = d[i]
    stats, = ref(key+"-stats")
    coefs = ref(key+"-b")
    names = [r["name"] for r in coefs]
    outcome = {"restricted":"grade76","raw":"grade76","projected":"grade76hat"}.get(
        key,"wage76" if i<=10 else key)
    assert fit["outcome"]==outcome and fit["covariance_parameter_names"]==names
    assert fit["include_intercept"] and fit["predictors"]==names[1:]
    assert fit["estimator"]==("2sls" if key.startswith("iv") else "ols")
    assert fit["covariance"]==("robust" if key.endswith("het") else "nonrobust")
    assert fit["sample"]=={"total_observations":N,"dropped_observations":0}
    assert fit["df_residual"]==int(stats["df_residual"])==N-len(names)
    assert fit["observation_count"]==N
    for name in ("r_squared","root_mse","log_likelihood"):
      if stats[name]:
        near(fit[name],stats[name],3e-10,1e-12)
      else:
        assert fit[name] is None
    for b,s in zip(fit["coefficients"],coefs,strict=True):
      assert b["name"]==s["name"]
      for field in ("value","standard_error","statistic","p_value"):
        near(b[field],s[field],3e-10,1e-11)
      counts[0]+=1
    for row,s in zip(fit["covariance_matrix"],ref(key+"-V"),strict=True):
      assert list(s)==names
      for x,y in zip(row,s.values(),strict=True):
        near(x,y,2e-11,1e-11)
        counts[1]+=1
    if i<=10:
      m, = [m for m in models if m["name"]==key]
      for k in ("estimator","outcome","predictors","include_intercept","coefficients",
                "covariance","covariance_matrix","covariance_parameter_names","df_residual",
                "observation_count","log_likelihood","r_squared","root_mse"):
        assert m[k]==fit[k],k
      assert m["reference_distribution"]=="student_t" and m["inference_degrees_of_freedom"]==2980
      assert m["sample"]=={"retained_indices":list(range(N)),"total_observations":N,
                           "dropped_observations":0,"weights":None,"cluster_groups":None}
      for k in ("residual","model","total"):
        near(m["linear_sums_of_squares"][k],stats[k],2e-9,0)
      if key.startswith("iv"):
        assert m["linear_specification"]=={"kind":"2sls","endogenous":["grade76","exp76","expsq76"],
          "instruments":["col4","age76","agesq76"],"exogenous":d[13]["predictors"]}
  assert counts==[295,8711]


def check_diagnostics(d,ref):
  variance, = ref("variance")
  bp = d[4]
  assert bp["method"]=="normal" and bp["directions"]==["fitted"]
  assert bp["sample"]==d[12]["models"][0]["sample"] and bp["df_numerator"]==1
  for key in ("statistic","p_value"):
    near(bp[key],variance[key],2e-11,0)
  stage = d[6]["first_stage"]
  assert stage==d[10]["first_stage"] and stage["test"]=="classical_excluded_instrument_partial_f"
  assert stage["coefficient_inference"]=="conventional_t_not_weak_iv_robust"
  for i,row,g in zip((15,18,21),stage["rows"],ref("first"),strict=True):
    test = d[i]
    assert row["observation_count"]==N and row["endogenous"]==g["endogenous"]
    assert row["excluded_instruments"]==["col4","age76","agesq76"]
    assert row["numerator_df"]==test["df"]==3 and row["denominator_df"]==test["df_residual"]==2980
    assert not test["is_chi2"] and test["constraints"]==["col4 = 0","age76 = 0","agesq76 = 0"]
    for k in ("partial_r_squared","shea_partial_r_squared"):
      near(row[k],g[k],5e-12,0)
    for x in (test["statistic"],row["f_statistic"]):
      near(x,g["f_statistic"],1e-9,1e-11)
    for x in (test["p_value"],row["p_value"]):
      near(x,g["p_value"],0,1e-9)
  rho, = ref("manual")
  c = d[29]
  assert c["variables"]==["x1minusx1tilda","x1hatminusx1hattilda"]
  assert c["observation_count"]==N and c["degrees_of_freedom"]==N-1 and not c["covariance"]
  near(c["matrix"][0][1],rho["correlation"],1e-12,0)
  near(d[30]["rows"][0][0],rho["squared"],1e-12,0)
  # Stored binary32 projections lead to a slightly different manual diagnostic.
  gap = stage["rows"][0]["shea_partial_r_squared"]-d[30]["rows"][0][0]
  assert 8.8e-9 < gap < 9e-9
  for i,key in [(2,"summary"),(31,"stage-summary")]:
    for a,r in zip(d[i]["rows"],ref(key),strict=True):
      assert a["count"]==N and a["variable"]==r["variable"]
      for k in ("mean","std_dev","minimum","maximum"):
        near(a[k],r[k],2e-11,1e-12)


def check_log(d,log):
  lines = log.splitlines()
  checks = []

  def check(token,x):
    assert token!="." and x is not None
    width = Decimal(5).scaleb(Decimal(token).as_tuple().exponent-1)
    checks.append((token,x,abs(Decimal(str(x))-Decimal(token))<=width))

  # All four columns including the two empty IV likelihood cells.
  models = d[12]["models"]
  start = next(i for i,l in enumerate(lines) if "Variable |    ols " in l)
  names = d[12]["parameter_names"][1:]+["intercept"]
  for j,name in enumerate(names):
    b,se = lines[start+2+2*j:start+4+2*j]
    assert b.partition("|")[0].strip()==("_cons" if name=="intercept" else name)
    for line,key in [(b,"value"),(se,"standard_error")]:
      for m,token in zip(models,line.partition("|")[2].split(),strict=True):
        cell, = [row for row in m["coefficients"] if row["name"]==name]
        check(token,cell[key])
  for j,(label,key) in enumerate([("N","observation_count"),("ll","log_likelihood"),("r2","r_squared"),
      ("rss","residual"),("mss","model"),("rmse","root_mse"),("df_r","df_residual")]):
    line = lines[start+63+j]
    assert line.partition("|")[0].strip()==label
    tokens = line.partition("|")[2].split()
    if label=="ll":
      assert len(tokens)==2 and all(m[key] is None for m in models[2:])
    for m,token in zip(models[:2] if label=="ll" else models,tokens,strict=True):
      check(token,m["linear_sums_of_squares"][key] if label in ("rss","mss") else m[key])
  assert len(checks)==266

  for i,prefix in [(2,". sum wage76 grade76"),(31,". sum grade76 grade76hat")]:
    section = log[log.index(prefix):].split("\n. ")[0]
    rows = {r["variable"]:r for r in d[i]["rows"]}
    source = [l for l in section.splitlines() if "|" in l and "Variable" not in l]
    assert len(source)==(33 if i==2 else 10)
    for line in source:
      label,_,tokens = line.partition("|")
      name = {"x1minusx1t~a":"x1minusx1tilda","x1hatminus~a":"x1hatminusx1hattilda"}.get(label.strip(),label.strip())
      for token,k in zip(tokens.split(),("count","mean","std_dev","minimum","maximum"),strict=True):
        check(token,rows[name][k])
  for label,key in [("chi2(1)","statistic"),("Prob > chi2","p_value")]:
    token, = [l.split()[-1] for l in lines if l.strip().startswith(label)]
    check(token,d[4][key])
  blocks = log.split(". test col4 age76 agesq76")[1:]
  for block,i in zip(blocks,[15,18,21],strict=True):
    test = d[i]
    section = block.split("\n. ")[0]
    f = re.search(r"F\(\s*(\d+),\s*(\d+)\)\s*=\s*(\S+)",section)
    assert int(f[1])==test["df"] and int(f[2])==test["df_residual"]
    check(f[3],test["statistic"])
    check(re.search(r"Prob > F =\s*(\S+)",section)[1],test["p_value"])
  r2 = re.findall(r"^(\.\d+)\s+r2 ",log,re.M)
  for token,i in zip(r2,[14,13,14,17,20,26],strict=True):
    check(token,d[i]["r_squared"])
  rho = log.split(". corr x1minusx1tilda x1hatminusx1hattilda")[1].split("\n. ")[0]
  assert "(obs=3010)" in rho
  source = [s for s in rho.splitlines() if s.startswith("x1")]
  for j,line in enumerate(source):
    for token,value in zip(line.partition("|")[2].split(),d[29]["matrix"][j][:j+1],strict=True):
      check(token,value)
  check(re.search(r"^(\.\d+)\s+Shea's partial",log,re.M)[1],d[30]["rows"][0][0])
  failures = [(i,t,x) for i,(t,x,passed) in enumerate(checks) if not passed]
  assert len(checks)==499 and not failures,(len(checks),failures)


def main(binary,source):
  with tempfile.TemporaryDirectory() as directory:
    work = Path(directory)
    for file,digest in FILES.items():
      shutil.copyfile(source/file,work/file)
      assert hashlib.sha256((work/file).read_bytes()).hexdigest()==digest,file
    with (work/"DATA66.csv").open("xb") as target:
      subprocess.run(["awk","-f",HERE/"data66_to_csv.awk",work/"DATA66.dat"],
                     stdout=target,check=True)
    subprocess.run(["Rscript","--vanilla",HERE/"reference_table_4_5.R",work,work/"ref"],
                   check=True)

    def ref(name):
      return read(work/"ref"/(name+".csv"))

    screen,txt = run(work,binary,"text")
    raw,path = run(work,binary,"json")
    assert path.read_bytes()==txt.read_bytes()
    events = [json.loads(line) for line in raw.splitlines()]
    assert all(e.get("schema_version")==1 and "error" not in e for e in events)
    kinds = ("Load SqlCreate Summarize Regression HetTest EstimateStore Regression EstimateStore "
             "Regression EstimateStore Regression EstimateStore EstimateTable Regression "
             "Regression Test Prediction Regression Test Prediction Regression Test Prediction "
             "Regression Prediction SqlCreate Regression Prediction SqlCreate Correlate Table "
             "Summarize Export").split()
    assert [e["result_type"] for e in events]==[name+"Result" for name in kinds]
    d = [e["data"] for e in events]
    check_data(read(work/"DATA66.csv"),read(path),ref)
    check_fits(d,ref)
    check_diagnostics(d,ref)
    check_log(d,(work/"mma04p4ivweak.txt").read_text(encoding="latin1"))
    for label in ("olshet","ivhet","Total SS","Residual SS","Model SS","Linear root MSE",
                  "Linear residual df","manual_shea_r2"):
      assert label in screen,label
    print("Table 4.5 OK | 177650 raw cells | 3010 rows | 295 coefficients | 8711 covariance entries")
    print("4 snapshots | 3 first stages | 499 printed values | 33 commands in both modes")


if __name__=="__main__":
  if not __debug__ or len(sys.argv)!=3:
    sys.exit("usage: python3 check_table_4_5.py BINARY DIRECTORY_WITH_THE_FOUR_ORIGINAL_FILES")
  main(Path(sys.argv[1]).resolve(strict=True),Path(sys.argv[2]).resolve(strict=True))
