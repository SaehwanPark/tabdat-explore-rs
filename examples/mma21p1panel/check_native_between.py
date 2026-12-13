#!/usr/bin/env python3
"""Audit unit-level inference and the three-column MOM Between comparison."""
import csv
import hashlib
import json
from pathlib import Path
import subprocess
import sys
import tempfile

from check_comparisons import ROOT, SOURCE, near
from check_bootstrap_matrices import between_single

LOG = "4de5e4335efb939deacf30a52b533b0959b371e1e78b9d33e64652fce56f126d"
RAGGED = ROOT.parents[1]/"tests/fixtures/mma21_between/unbalanced.csv"


def read_csv(path):
  with path.open() as src:
    return list(csv.DictReader(src))


def detailed(log, fit, single):
  section = log.split(". xtreg lnhr lnwg, be i(id)",1)[1].split(". estimates store bextreg",1)[0]
  rows = [line.split("|") for line in section.splitlines() if "|" in line]
  for (label, data), j in zip(rows[1:], (1,0), strict=True):
    assert label.strip() == ("lnwg" if j else "_cons")
    c = fit["coefficients"][j]
    cells = [c["value"], c["standard_error"], c["statistic"], c["p_value"], *fit["confidence_intervals_95"][j]]
    for k,(token,value) in enumerate(zip(data.split(),cells,strict=True)):
      tolerance = 0.5 * 10**-len(token.split(".")[1])
      if j==1 and k==0:
        assert abs(value-float(token))>tolerance and abs(single-float(token))<=tolerance
      else:
        assert abs(value-float(token))<=tolerance,(label,token,value)
  stats = fit["mean_fit"]
  for key,value,places in [
    ("within",fit["within_correlation_squared"],4),("between",stats["r_squared"],4),
    ("overall",fit["overall_correlation_squared"],4),("F(1,530)",stats["f_statistic"],2),
    ("Prob > F",fit["slope_test_p_value"],4),("sd(u_i + avg(e_i.))",stats["root_mse"],7),
    ("Number of obs",fit["observation_count"],0),("Number of groups",fit["group_count"],0),
  ]:
    actual = section.split(key,1)[1].split("=",1)[1].split()[0]
    assert abs(value-float(actual))<=0.5*10**-places, (key,actual,value)


def author(log, models, sums):
  section = log.split(". estimates table bextreg bebyols behet,",1)[1].split("legend: b/se",1)[0]
  labels = [line.split("|") for line in section.splitlines() if "|" in line]
  expected = [("Variable",["bextreg","bebyols","behet"])]
  for label,terms,j in [("lnwg",[0],1),("avelnwg",[1,2],1),("_cons",range(3),0)]:
    for key in ("value","standard_error"):
      expected.append((label if key=="value" else "",
                       [m["coefficients"][j][key] if i in terms else None for i,m in enumerate(models)]))
  within = models[0]["linear_panel_statistics"]
  rss,mss,rmse,df = sums
  near(within["residual_sum_of_squares"],rss,"rss")
  near(within["total_sum_of_squares"]-rss,mss,"mss")
  expected += [("N",[m["observation_count"] for m in models]),
               ("ll",[m["log_likelihood"] for m in models]),
               ("r2",[within["r_squared"], *[m["r_squared"] for m in models[1:]]]),
               ("tss",[None]*3), ("rss",[rss]*3), ("mss",[mss]*3),
               ("rmse",[within["root_mse"], *[m["root_mse"] for m in models[1:]]]),
               ("df_r",[m["df_residual"] for m in models])]
  near(rmse,within["root_mse"],"root MSE")
  assert df==530
  filled = blank = 0
  for (label,line),(key,values) in zip(labels,expected,strict=True):
    assert label.strip()==key and len(line)==39
    for i,value in enumerate(values):
      token = line[i*13:(i+1)*13].strip()
      if key=="Variable":
        assert token==value
      elif value is None:
        assert token==""
        blank += 1
      else:
        assert token==f"{value:.3f}", (key,token,value)
        filled += 1
  assert (filled,blank)==(33,9)


def audit(events, ref, tag):
  def data(kind):
    return [e["data"] for e in events if e["result_type"]==kind]
  assert all(e["schema_version"]==1 and "error" not in e for e in events)
  mom = tag=="mom"
  y, x = ("lnhr",["lnwg"]) if mom else ("y",["x","z"])
  keys = [str(i//10+1) for i in range(5320)] if mom else [r["id"] for r in read_csv(RAGGED)]
  positions = list(range(5320)) if mom else [0,1,3,4,5,6,7,9,10,11,12,13,16,17]
  means = read_csv(ref/(tag+"_means.csv"))
  assert len(means)==(532 if mom else 8)
  count = 0
  fits = data("BetweenEffectsResult")
  reports = data("EstimateTableResult")
  assert len(fits)==len(data("LincomResult"))==len(data("TestResult"))==2
  for i,fit in enumerate(fits):
    assert fit["outcome"]==y and fit["predictors"]==x
    assert fit["estimator"]=="between_effects" and fit["unit_weighting"]=="equal"
    assert (fit["entity_variable"],fit["time_variable"])==("id","year")
    assert fit["group_count"]==len(means) and fit["observation_count"]==len(positions)
    assert fit["sample"]==dict(total_observations=len(keys),retained_indices=positions,
      dropped_observations=len(keys)-len(positions),cluster_groups=[keys[k] for k in positions],weights=None)
    assert fit["covariance"]==("hc1_between_unit_means" if i else "model_based_between")
    assert fit["covariance_parameter_names"]==[c["name"] for c in fit["coefficients"]]==["intercept",*x]
    assert fit["reference_distribution"]=="student_t"
    df = len(means)-1-len(x)
    assert fit["inference_degrees_of_freedom"]==df and fit["slope_test_numerator_df"]==len(x)
    for unit,a,b,row in zip(fit["units"],fit["mean_fitted_values"],fit["mean_residuals"],means,strict=True):
      assert unit["key"]==row["id"] and unit["observation_count"]==int(row["size"])
      for value,name in zip([unit["response_mean"],*unit["predictor_means"],a,b],[y,*x,"xb","residual"],strict=True):
        near(value,float(row[name]),name)
    inputs = {**fit,"lincom":data("LincomResult")[i]}
    for r in read_csv(ref/f"{tag}{i+1}.csv"):
      actual = inputs
      for key in r["field"].split("/"):
        actual = actual[int(key) if key.isdigit() else key]
      near(actual,float(r["value"]),r["field"])
      count += 1
    joint = data("TestResult")[i]
    assert (joint["df"],joint["df_residual"],joint["is_chi2"])==(len(x),df,False)
    near(joint["statistic"],fit["mean_fit"]["f_statistic"],"F")
    near(joint["p_value"],fit["slope_test_p_value"],"p_value")
    saved = reports[i]["models"][0] if mom else reports[0]["models"][i]
    for field in ("sample","observation_count","coefficients","covariance_matrix","covariance",
                  "inference_degrees_of_freedom","predictors","outcome","estimator"):
      assert saved[field]==fit[field]
    assert saved["linear_panel_statistics"]["fit_count"]==len(means) and saved["panel"]["group_count"]==len(means)
    if mom:
      manual = reports[i]["models"][1]
      assert manual["observation_count"]==532 and manual["df_residual"]==df
      for c,d in zip(fit["coefficients"],manual["coefficients"],strict=True):
        for k in ("value","standard_error","statistic","p_value"):
          near(d[k],c[k],k)
      for a,b in zip(fit["covariance_matrix"],manual["covariance_matrix"],strict=True):
        for v,w in zip(a,b,strict=True):
          near(v,w,"covariance")
  assert count==(74 if mom else 96)
  return fits, reports, means


def main(binary,source,ref):
  raw = source/"MOM.dat"
  output = source/"mma21p2panmanual.txt"
  assert hashlib.sha256(raw.read_bytes()).hexdigest()==SOURCE
  assert hashlib.sha256(output.read_bytes()).hexdigest()==LOG
  log = output.read_text()
  with tempfile.TemporaryDirectory() as tmp:
    base = Path(tmp)
    for mode in ("text","json"):
      work = base/mode
      work.mkdir()
      subprocess.run(["sh",ROOT/"prepare.sh",raw,work/"MOM.csv"],check=True)
      result = subprocess.check_output([binary,"--"+mode,"-f",ROOT/"native_between.td"],cwd=work,text=True)
      if mode=="text":
        assert "Between mean rows\t532\tNA\tNA\n" in result
        assert "N\t5320\t532\t532\n" in result and "Student t(530)" in result
        continue
      events = list(map(json.loads,result.splitlines()))
      fits,reports,means = audit(events,ref,"mom")
      detailed(log,fits[0],between_single(raw))
      assert [m["name"] for m in reports[0]["models"]]==["bextreg","bebyols","behet"]
      assert reports[0]["models"][2]==reports[1]["models"][1]
      author(log,reports[0]["models"],events[-2]["data"]["rows"][0])
      filename = "panel_native_between.csv"
      assert (base/"text"/filename).read_bytes()==(work/filename).read_bytes()
      for row,expected in zip(read_csv(work/filename),means,strict=True):
        assert float(row["id"])==int(expected["id"]) and int(row["model_rows"])==10
        for key,field in zip(["avelnhr","avelnwg","mean_native_xb","mean_native_e","mean_ols_xb","mean_ols_e"],
                             ["lnhr","lnwg","xb","residual","xb","residual"],strict=True):
          near(float(row[key]),float(expected[field]),key)
    script = base/"ragged.td"
    script.write_text(f'use "{RAGGED}"\n' + "".join(
      f"xtreg y x z, be id(id) time(year) {option}\n"
      f"estimates store fit{i}\nlincom _cons + 2*x - z\ntest x z\n"
      for i,option in enumerate(["","robust"])) + "estimates table fit0 fit1\n")
    report = subprocess.check_output([binary,"--json","-f",script],cwd=base,text=True)
    audit(list(map(json.loads,report.splitlines())),ref,"ragged")
    print("170 fit and inference checks, 540 means under both covariances, 532 identical exported rows")
    print("33 printed comparison values and 9 blanks, 19/20 detailed values directly, one on binary32 input")


if __name__ == "__main__":
  if len(sys.argv)!=4:
    raise SystemExit("usage: check_native_between.py binary source_dir reference_dir")
  main(*(Path(s).resolve() for s in sys.argv[1:]))
