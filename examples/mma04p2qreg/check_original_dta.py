#!/usr/bin/env python3
"""Check paired quantile fits against original Stata inputs and independent R."""
import csv
from decimal import Decimal
import hashlib
import json
import math
from pathlib import Path
import re
import statistics
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
PINS = {
  "qreg0902.dta":"dde11a4259bca28c44a3d193b36672a256c169ccb1a387ff80f58bb151a8415a",
  "mma04p2qreg.do":"3837831ec2c0693419474203328c227c941d582973380e0c29d60385bcee0c78",
  "mma04p2qreg.txt":"587cddbc752d981506bdd268219c5cc781bae1d93fef798aebe6ba16b3b867dc",
}
N = 5006
TERMS = [f"q{i/20:g}:{name}" for i in range(1,20) for name in ("intercept","lntotal")]


def read(path):
  with path.open(newline="") as f:
    return list(csv.DictReader(f))


def near(x,y,atol=1e-10,rtol=1e-12):
  a,b = float(x),float(y)
  assert math.isfinite(a) and math.isfinite(b) and abs(a-b)<=atol+rtol*abs(b),(x,y)


def fields(entry,path):
  for key in path.strip("/").split("/"):
    entry = entry[int(key)] if isinstance(entry,list) else entry[key]
  return entry


def inputs(native,work,d):
  raw = read(native/"qreg_source.csv")
  ref = read(work/"ref/source.csv")
  assert len(raw)==5999 and len(raw[0])==10
  assert [c["data_type"] for c in d[0]["dataset"]["columns"]]==[
    "TINYINT","SMALLINT","FLOAT","FLOAT","TINYINT","INTEGER","FLOAT","FLOAT","FLOAT"]
  for i,(row,expected) in enumerate(zip(raw,ref,strict=True),1):
    assert list(row)==list(expected) and row["source_row"]==str(i)
    for k,x in row.items():
      assert (x=="")== (expected[k]==""),(i,k)
      if x:
        near(x,expected[k],0,0)
  selected = [x for x in raw if x["lhhex12m"]]
  assert len(selected)==N and sum(float(x["lhhex12m"])==0 for x in selected)==2
  rows = read(native/"qreg_predictions.csv")
  assert list(rows[0])==["source_row","lntotal","lnmed","q10","q50","q90"]
  for x,y,row in zip(rows,read(work/"single/predictions.csv"),selected,strict=True):
    assert x["source_row"]==y["source_row"]==row["source_row"]
    near(x["lnmed"],row["lhhex12m"],0,0)
    near(x["lntotal"],row["lhhexp1"],0,0)
    for k in ("q10","q50","q90"):
      near(x[k],y[k])
  for i in (6,7,8,10,12,14):
    assert d[i]["observation_count"]==N and d[i]["outcome"]=="lnmed"
    assert d[i]["include_intercept"] and d[i]["predictors"]==["lntotal"]
    assert d[i]["sample"]=={"total_observations":N,"dropped_observations":0}
  assert d[16]=={"checked":N,"failed":0}
  return rows


def regressions(work,d):
  ols = read(work/"ref/ols.csv")
  for i,kind in ((6,"v"),(7,"hc")):
    fit = d[i]
    assert fit["covariance"]==("nonrobust" if i==6 else "robust")
    assert fit["df_residual"]==N-2 and fit["covariance_parameter_names"]==["intercept","lntotal"]
    for b,v,g in zip(fit["coefficients"],fit["covariance_matrix"],ols,strict=True):
      near(b["value"],g["value"])
      for j,cell in enumerate(v):
        near(cell,g[kind+"0"+str(j)])
  gold = read(work/"single/reference.csv")
  assert len(gold)==66
  for row in gold:
    fit = d[{"q10":8,"q50":10,"q90":12}[row["case"]]]
    assert fit["covariance"]=="iid_location_hall_sheather_residual_spacing"
    x = fields(fit,row["path"])
    if row["path"].endswith("p_value"):
      near(x,row["value"],0,2e-10)
    else:
      near(x,row["value"])


def bootstrap(native,work,d):
  report = d[14]
  assert report["covariance_parameter_names"]==[b["name"] for b in report["coefficients"]]==TERMS
  assert report["quantiles"]==[i/20 for i in range(1,20)] and report["replications"]==200
  assert report["seed"]=="10101" and report["rng"]=="xoshiro256++/splitmix64/u64-rejection-v1"
  assert report["covariance_convention"]=="common_iid_pairs_b_minus_1"
  assert report["interval_method"]=="percentile_r_type7" and report["simultaneous_coverage"] is False
  gold = read(work/"ref/reference.csv")
  assert len(gold)==1672
  for item in gold:
    near(fields(report,item["path"]),item["value"])
  table = report["coefficient_draws"]
  assert table["table_name"]=="refits" and table["dataset"]["row_count"]==7600
  assert table["coefficient_index_base"]==0 and table["replicate_base"]==1
  draws = read(native/"qreg_refits.csv")
  expected = read(work/"ref/refits.csv")
  paired = read(native/"qreg_contrasts.csv")
  assert len(draws)==7600 and len(paired)==len(expected)==200
  differences = []
  for i,(row,ref) in enumerate(zip(paired,expected,strict=True)):
    block = draws[i*38:(i+1)*38]
    assert int(row["replicate"])==i+1
    for j,(saved,actual) in enumerate(zip(block,ref.values(),strict=True)):
      assert int(saved["replicate"])==i+1 and int(saved["observation_count"])==N
      assert int(saved["coefficient_index"])==j and saved["term"]==TERMS[j]
      near(saved["estimate"],actual)
    near(row["b25"],block[9]["estimate"],0,0)
    near(row["b75"],block[29]["estimate"],0,0)
    differences.append(float(row["b75"])-float(row["b25"]))
    near(row["difference"],differences[-1],0,0)
  ref, = read(work/"ref/paired.csv")
  delta = report["coefficients"][29]["estimate"]-report["coefficients"][9]["estimate"]
  se = statistics.stdev(differences)
  near(d[29]["rows"][2]["std_dev"],se)
  near(delta,ref["estimate"])
  near(se,ref["se"])
  near((delta/se)**2,ref["F"])
  return (delta/se)**2


def printed(d,rows,log,f_value):
  def agrees(x,token):
    place = Decimal(token).as_tuple().exponent
    return abs(Decimal(str(x))-Decimal(token))<=Decimal(5).scaleb(place-1)

  count = 0
  def check(x,token):
    nonlocal count
    assert agrees(x,token),(x,token)
    count += 1

  for row in d[5]["rows"]:
    tokens = re.search(r"^ +"+row["variable"]+r" +\| +(\d+ +\S+ +\S+ +\S+ +\S+)",log,re.M)[1].split()
    for key,t in zip(("count","mean","std_dev","minimum","maximum"),tokens,strict=True):
      check(row[key],t)
  printed_rows = [line.split("|")[1].split() for line in log.splitlines()
                  if re.match(r"^ *(lntotal|_cons) +\|",line) and len(line.split("|")[1].split())==6]
  assert len(printed_rows)==48
  f = re.findall(r"F\(\s*1,\s*5004\)\s*=\s*(\S+)",log)
  assert len(f)==3
  for i,fit in enumerate(d[6:8]):
    for k,b in enumerate(fit["coefficients"]):
      record = printed_rows[i*2+1-k]
      for key,t in zip(("value","standard_error","statistic","p_value"),record[:4],strict=True):
        check(b[key],t)
    check(fit["coefficients"][1]["statistic"]**2,f[i])
    for field,label in (("r_squared","R-squared"),("root_mse","Root MSE")):
      check(fit[field],re.findall(r"(?<!Adj )"+label+r" += +(\S+)",log)[i])
  check(d[6]["adjusted_r_squared"],re.search(r"Adj R-squared += +(\S+)",log)[1])

  raw = re.findall(r"Raw sum of deviations +(\S+)",log)
  minima = re.findall(r"Min sum of deviations +(\S+)",log)
  pseudo = re.findall(r"Pseudo R2 += +(\S+)",log)
  assert len(raw)==len(minima)==3 and len(pseudo)==22
  for i,j in enumerate((8,10,12)):
    fit = d[j]
    check(fit["null_check_loss"]*2,raw[i])
    check(fit["check_loss"]*2,minima[i])
    check(fit["pseudo_r_squared"],pseudo[i])
    for k,b in enumerate(fit["coefficients"]):
      record = printed_rows[5+i*2-k]
      check(b["value"],record[0])
      # Stata 8 and the native Hall-Sheather residual spacing SE differ.
      assert not agrees(b["standard_error"],record[1])

  estimates = d[14]["coefficients"]
  mismatch = {}
  for i,b in enumerate(estimates):
    point,se = printed_rows[10+(i^1)][:2]
    if not agrees(b["estimate"],point):
      mismatch[b["name"]] = (b["estimate"],point)
    else:
      count += 1
    assert not agrees(b["standard_error"],se)
  assert set(mismatch)=={"q0.75:intercept","q0.85:intercept","q0.85:lntotal"},mismatch
  assert not agrees(f_value,f[-1])
  # Recover each pseudo R² from the reported point estimates and exact sample.
  ys = sorted(float(row["lnmed"]) for row in rows)
  def loss(tau,a,b):
    residuals = (float(row["lnmed"])-a-b*float(row["lntotal"]) for row in rows)
    return math.fsum(u*(tau-int(u<0)) for u in residuals)
  for i,t in enumerate(pseudo[3:]):
    tau = (i+1)/20
    null = loss(tau,ys[math.ceil(N*tau)-1],0)
    actual = loss(tau,estimates[i*2]["estimate"],estimates[i*2+1]["estimate"])
    check(1-actual/null,t)
  assert count==102
  print(f"{count} published numbers matched. Old and current squared slope statistics {f[-1]}, {f_value:.8f}.")
  print("Outside printed precision",mismatch)
  print("6 analytic and 38 bootstrap SEs differ from the historical log.")


def audit(native,band,work,log):
  events = [json.loads(line) for line in (native/"events").read_text().splitlines()]
  kinds = ("Load SqlCreate Export SqlCreate Isid Summarize Regression Regression "
           "QuantileRegression Prediction QuantileRegression Prediction QuantileRegression Prediction "
           "QuantileBootstrap Prediction Assert Drop Export Label Label Label Label Label "
           "PlotArtifact Activate Export SqlCreate Generate Summarize Export").split()
  assert all(e["schema_version"]==1 and "error" not in e for e in events)
  assert [e["result_type"] for e in events]==[s+"Result" for s in kinds]
  d = [e["data"] for e in events]
  rows = inputs(native,work,d)
  regressions(work,d)
  printed(d,rows,log,bootstrap(native,work,d))
  assert (band/"qreg.csv").read_bytes()==(native/"qreg_source.csv").read_bytes()
  subprocess.run([sys.executable,"-B",HERE/"check_figure.py",work/"single/predictions.csv",
                  native/"quantile_lines.svg"],check=True)
  subprocess.run([sys.executable,"-B",HERE/"check_figure_4_1.py",band/"events",
                  work/"ref/figure_4_1.csv",band/"quantile_slope_bands.svg"],check=True)
  print("R checks passed for all 5999 records, 5006 selected rows, 15018 predictions, "
        "7600 paired coefficients, 200 contrasts and both figures.")


def main(source,native,band):
  for name,digest in PINS.items():
    assert hashlib.sha256((source/name).read_bytes()).hexdigest()==digest,name
  log = (source/"mma04p2qreg.txt").read_text(encoding="latin1")
  with tempfile.TemporaryDirectory() as folder:
    work = Path(folder)
    oracle = HERE.parents[1]/"crates/tabdat-stats/tests/fixtures/bootstrap/draws.py"
    subprocess.run([sys.executable,"-B",oracle,"--draws","10101","5006","200",work/"draws.csv"],
                   check=True)
    subprocess.run(["Rscript","--vanilla",HERE/"joint_bootstrap_reference.R",source/"qreg0902.dta",
                    work/"draws.csv",work/"ref"],check=True)
    subprocess.run(["Rscript","--vanilla",HERE/"quantiles_reference.R",work/"ref/source.csv",
                    work/"single"],check=True)
    audit(native,band,work,log)


if __name__=="__main__":
  if not __debug__ or len(sys.argv)!=4:
    sys.exit("usage: python3 check_original_dta.py SOURCE_DIR REFITS_DIR BANDS_DIR")
  main(*(Path(arg).resolve(strict=True) for arg in sys.argv[1:]))
