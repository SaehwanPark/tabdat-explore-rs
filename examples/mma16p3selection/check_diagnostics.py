#!/usr/bin/env python3
"""Audit the two-step diagnostics, reported precision and design provenance."""
from decimal import Decimal
from pathlib import Path
import re
import subprocess
import sys
import tempfile

import check_levels as levels
import check_reference as base
import check_twopart as part
from check_reports import printed

HERE = Path(__file__).resolve().parent
OUTPUT = "rand_diagnostics.csv"
N, POSITIVE = part.N, part.POSITIVE
DETAIL = ["invmillh2s","probselh2s","zprimea","ystarh2s"]
MANUAL = ["yposh2s","yposmanual","invmillh2s","invmillsmanual","probselh2s","pselmanual"]
FITS = [(58,"first"), (59,"second"), (60,"baseline"), (65,"manual"), (70,"quadratic")]
DESIGNS = [(61,"baseline"), (62,"with"), (63,"baseline"), (64,"spenders"),
           (66,"manual"), (71,"quadratic")]


def check_generated(rows,ref):
  assert len(rows) == N and all(len(r)==69 for r in rows)
  for actual,expected in zip(rows,ref("generated"),strict=True):
    assert actual["source_row"] == expected["source_row"]
    for name,value in expected.items():
      part.near(actual[name], value, 1e-11 if name=="manual_full" else 3e-14, 0)
  for x,y,count,maximum in [
    ("pselmanual","probselh2s",0,0),
    ("invmillsmanual","invmillh2s",1915,2**-23),
    ("yposmanual","yposh2s",116,2**-21),
  ]:
    delta = [abs(float(r[x])-float(r[y])) for r in rows]
    assert sum(t>0 for t in delta)==count and max(delta)==maximum


def check_designs(d,rows,ref):
  positions = [i for i,r in enumerate(rows) if float(r["MED"])>0]
  assert len(positions)==POSITIVE
  for i,key in DESIGNS:
    out = d[i]
    spectrum,shares = ref(key+"-spectrum"),ref(key+"-shares")
    names = [r["name"] for r in shares]
    k = len(names)
    sample = positions if i>=64 else list(range(N))
    retained = i in (61,66,71)
    assert out["source"] == ("retained" if retained else "current")
    assert out["estimator"] == ("ols" if retained else None)
    assert out["eligible_rows"] == (None if retained else len(sample))
    assert out["weight_variable"] is None and out["include_intercept"]
    assert out["total_observations"] == N and out["observation_count"] == len(sample)
    assert out["retained_indices"] == sample and out["parameter_names"] == names
    assert out["rank"] == k == len(spectrum) and len(out["variance_proportions"]) == k
    largest = out["singular_values"][0]
    part.near(out["rank_tolerance"],len(sample)*sys.float_info.epsilon*largest,0,1e-14)
    assert out["condition_number"] == out["condition_indices"][-1]
    for field,target,atol in [("singular_values","s",2e-13), ("eigenvalues","eigenvalue",5e-13),
                              ("condition_indices","index",5e-12), ("condition_indices","eigen_index",5e-10)]:
      for x,expected in zip(out[field],spectrum,strict=True):
        part.near(x,expected[target],atol,0)
    for values,row in zip(out["variance_proportions"],shares,strict=True):
      part.near(sum(values),1,5e-15,0)
      assert len(values)==k
      for j,x in enumerate(values,1):
        assert 0<=x<=1
        part.near(x,row["X"+str(j)],5e-12,0)
  for name in ["parameter_names","retained_indices","eigenvalues","condition_indices","variance_proportions"]:
    assert d[61][name]==d[63][name]


def check_ols(d,ref):
  for i,key in FITS:
    fit = d[i]
    coefficients = ref(key+"-b")
    names = [r["name"] for r in coefficients]
    assert fit["outcome"] == ("invmillh2s" if i<=60 else "LNMED")
    assert fit["estimator"] == "ols" and fit["covariance"]=="nonrobust"
    assert fit["include_intercept"] and fit["predictors"]==names[1:]
    assert fit["covariance_parameter_names"]==names
    assert fit["log_likelihood_convention"]=="gaussian_working_model_ml_variance_rss_over_n"
    n = N if i<=60 else POSITIVE
    assert fit["sample"] == {"dropped_observations":N-n,"total_observations":N}
    assert fit["observation_count"]==n and fit["df_residual"]==n-len(names)
    summary, = ref(key+"-fit")
    for name,value in summary.items():
      part.near(fit[name],value,2e-10 if name=="log_likelihood" else 1e-12,0)
    for b,r in zip(fit["coefficients"],coefficients,strict=True):
      assert b["name"]==r["name"]
      for name in ("value","standard_error","statistic","p_value"):
        part.near(b[name],r[name],1e-11,1e-13)
    for a,r in zip(fit["covariance_matrix"],ref(key+"-V"),strict=True):
      assert list(r)==names
      for x,y in zip(a,r.values(),strict=True):
        part.near(x,y,1e-12,0)


def check_summaries(d,ref):
  gold = {row["name"]:row for row in ref("summary")}
  for i,terms in [(55,DETAIL),(69,MANUAL)]:
    for row,name in zip(d[i]["rows"],terms,strict=True):
      assert row["variable"]==name and row["count"]==N
      for field in part.FIELDS:
        part.near(row[field],gold[name][field],1e-12,0)
  assert d[56]["quantile_method"]=="linear_type_7"
  assert [r["summary"] for r in d[56]["rows"]]==d[55]["rows"]
  quantiles = {(r["summary"]["variable"],p["percentile"]):p["value"]
               for r in d[56]["rows"] for p in r["percentiles"]}
  assert len(quantiles)==36
  headers = ["term","pct","percentile_value","tail_value","variance","skewness","kurtosis"]
  assert d[57]["headers"]==headers
  for row,r in zip(d[57]["rows"],ref("detail"),strict=True):
    assert row[:2]==[r["term"],int(r["pct"])] and len(row)==7
    part.near(quantiles[tuple(row[:2])],r["type7"],2e-12,0)
    for name,x in zip(headers[2:],row[2:],strict=True):
      if r[name]:
        part.near(x,r[name],2e-12,0)
      else:
        assert x is None


def check_published(log,d,ref):
  # Audit displayed numeric precision independently of the full precision gates.
  log = log.split(". * (2C)")[1].split(". ************ (3)")[0]
  log = log.replace("invmillsma~l","invmillsmanual")
  checks = []
  for i,terms in [(55,DETAIL),(69,MANUAL)]:
    count,misses = part.source_panel(log,"sum",terms,N,d[i])
    assert count==5*len(terms) and not misses, misses
  for variable,column,index in [("condnum1",62,-1), ("condnum2",62,-2),
                                ("condnumnoinvmills1",63,-1), ("condnumnoinvmills2",63,-2)]:
    token, = re.findall(r"^\s*"+variable+r"\s*=\s*(\S+)",log,re.M)
    checks.append((variable,token,d[column]["condition_indices"][index]))
  tables = log.split(". regress ")[0].split("Percentiles      Smallest")[1:]
  historical = {(row[0],row[1]):row[2:] for row in d[57]["rows"]}
  for name,table in zip(DETAIL,tables,strict=True):
    lines = [l.split() for l in table.splitlines() if re.match(r"^\s*\d+%",l)]
    assert len(lines)==9
    for tokens in lines:
      pct = int(tokens[0][:-1])
      x,tail,*moments = historical[name,pct]
      checks.append(((name,pct),tokens[1],x))
      if pct!=50:
        checks.append(((name,pct,"tail"),tokens[2],tail))
    for j,pct in enumerate((90,95,99)):
      line, = [t for t in lines if t[0]==str(pct)+"%"]
      checks.append(((name,pct,"moment"),line[-1],historical[name,50][2+j]))

  blocks = [s.split("\n.")[0] for s in log.split(". regress ")[1:]]
  compatible = []
  for (i,key),block in zip(FITS,blocks,strict=True):
    low,high = 0.0, float("inf")
    fit = d[i]
    for label,field in [("Number of obs","observation_count"),("R-squared","r_squared"),
                        ("Adj R-squared","adjusted_r_squared"),("Root MSE","root_mse")]:
      token = re.search(label+r"\s*=\s*(\S+)",block)[1]
      checks.append(((key,field),token,fit[field]))
    df = re.search(r"F\(\s*(\d+),\s*(\d+)\)",block)
    assert int(df[1])==len(fit["predictors"]) and int(df[2])==fit["df_residual"]
    for b,r in zip(fit["coefficients"],ref(key+"-b"),strict=True):
      label = "_cons" if b["name"]=="intercept" else b["name"]
      line, = [l for l in block.splitlines() if l.partition("|")[0].strip()==label]
      values = [b[k] for k in ("value","standard_error","statistic","p_value")]
      # The CLI coefficients omit endpoints. Check these separately against R.
      values.extend((float(r["lower"]),float(r["upper"])))
      for j,(token,x) in enumerate(zip(line.partition("|")[2].split(),values,strict=True)):
        checks.append(((key,label,j),token,x))
        if j>=4:
          # Intersect the ranges of t critical values that round to these
          # endpoints, conditional on the independently estimated b and SE.
          half = 0.5*10**Decimal(token).as_tuple().exponent / float(r["standard_error"])
          center = abs(float(token)-float(r["value"]))/float(r["standard_error"])
          low,high = max(low,center-half),min(high,center+half)
    critical = (float(r["upper"])-float(r["lower"]))/(2*float(r["standard_error"]))
    assert low <= high
    compatible.append(low<=critical<=high)
    if key in ("baseline","manual","quadratic"):
      assert 0 < critical-high < 8e-8
  assert compatible==[True,True,False,False,False]
  misses = [(where,token,x) for where,token,x in checks if not printed(x,token)]
  assert len(checks)==476
  assert [(key,label,j,token) for (key,label,j),token,x in misses]==[
    ("baseline","HLTHF",4,"-.0894435"), ("manual","EDUCDEC",4,"-.0180922"),
    ("quadratic","LC",4,"-.1833009"), ("quadratic","PHYSLIM",4,".1753217"),
    ("quadratic","HLTHF",4,".2439716"), ("quadratic","FEMALE",5,".9005056"),
    ("quadratic","invmillsmanual",4,"-.6003768"), ("quadratic","invmillsmanual",5,"4.920001"),
    ("quadratic","invmillssq",5,".3549381")
  ],misses
  assert all(abs(float(token)-x)<10**Decimal(token).as_tuple().exponent for _,token,x in misses)


def main(binary,source):
  with tempfile.TemporaryDirectory() as directory:
    work = Path(directory)
    gates = part.prepare(work,source)
    for script,args in [
      ("reference_levels.R",["two_part/values.csv","quantities.csv","levels"]),
      ("reference_diagnostics.R",["full.asc","levels/levels.csv","diagnostics"]),
    ]:
      subprocess.run(["Rscript","--vanilla",HERE/script,*args],cwd=work,check=True)
    events,screen,rows = part.run(work,binary,"diagnostics.td",OUTPUT)
    assert [e["result_type"] for e in events[54:]]==[
      "SqlCreateResult","SummarizeResult","SummarizeDetailResult","TableResult",
      "RegressionResult","RegressionResult","RegressionResult",
      "ConditionResult","ConditionResult","ConditionResult","ConditionResult",
      "RegressionResult","ConditionResult","PredictionResult","SqlCreateResult",
      "SummarizeResult","RegressionResult","ConditionResult","ExportResult"]
    for output in (part.OUTPUT,levels.OUTPUT):
      assert (work/"json"/output).read_bytes()==(work/"text"/output).read_bytes()
    d = [e["data"] for e in events]
    log = (work/"mma16p3selection.txt").read_text()
    gold = base.read_csv(work/"levels"/"levels.csv")
    part.check_inputs(work,rows)
    part.check_fits(gates,d[2],d[5])
    part.check_points(rows,gold,d[5])
    levels.compare_fits(d[15],d[30],rows,gates)
    levels.compare_points(rows,gold)
    levels.compare_panels(events[:54],work/"levels",log)

    def ref(label):
      return base.read_csv(work/"diagnostics"/(label+".csv"))

    check_generated(rows,ref)
    check_designs(d,rows,ref)
    check_ols(d,ref)
    check_summaries(d,ref)
    check_published(log,d,ref)
    for token in ("82.333696","36.660119","83.328093","161.717408",
                  "current design","retained design  ols","invmillh2s 0.836","invmillsmanual 0.946"):
      assert token in screen, token
  print("Verified six condition spectra and variance decompositions, five OLS fits and 44,592 generated values.")
  print("All 402 directly compared printed fields agree. Of 124 R interval endpoints, 115 agree and nine differ.")


if __name__=="__main__":
  if not __debug__ or len(sys.argv)!=3:
    raise SystemExit("usage: python3 check_diagnostics.py binary author_folder")
  main(*(Path(x).resolve() for x in sys.argv[1:]))
