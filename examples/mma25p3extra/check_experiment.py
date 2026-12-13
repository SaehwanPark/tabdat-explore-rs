#!/usr/bin/env python3
"""Check all trial summaries, the two fits, test, CIs and fitted means."""
from pathlib import Path
import struct
import sys

from audit_extra import compare_summaries, sources
from audit import near, read_csv, records, rounds


def check_models(reports,ref):
  stats, = read_csv(ref/"fit.csv")
  coefficients = read_csv(ref/"coefficients.csv")
  assert len(coefficients)==4
  names = ["intercept","treat"]
  table, = reports["EstimateTableResult"]
  assert table["parameter_names"]==names
  for i,(fit,stored,kind) in enumerate(zip(reports["RegressionResult"],table["models"],
      ["nonrobust","robust"],strict=True)):
    assert fit["observation_count"]==445 and fit["outcome"]=="re78"
    assert fit["covariance_parameter_names"]==names and fit["covariance"]==kind
    assert fit["estimator"]=="ols" and fit["include_intercept"] is True
    assert fit["sample"]==dict(total_observations=445,dropped_observations=0)
    assert fit["df_residual"]==stored["inference_degrees_of_freedom"]==443
    assert stored["sample"]==dict(total_observations=445,dropped_observations=0,
      retained_indices=list(range(445)),cluster_groups=None,weights=None)
    assert stored["name"]==["benchmark","hc1"][i] and stored["reference_distribution"]=="student_t"
    assert stored["predictors"]==["treat"] and stored["cluster_variable"] is None
    for k in ("estimator","coefficients","outcome","covariance","covariance_matrix","df_residual",
        "covariance_parameter_names","log_likelihood","observation_count","r_squared","root_mse"):
      assert fit[k]==stored[k],k
    for k in ("r_squared","adjusted_r_squared","root_mse","log_likelihood"):
      near(fit[k],stats[k],k,rtol=1e-10)
    for a,v,e in zip(fit["coefficients"],fit["covariance_matrix"],coefficients[i*2:i*2+2],strict=True):
      assert a["name"]==e["name"] and e["covariance"]==kind
      for field in ("value","standard_error","statistic","p_value"):
        near(a[field],e[field],field,rtol=1e-9,atol=0)
      for value,term in zip(v,names,strict=True):
        near(value,e["v_"+term],term,rtol=1e-10,atol=0)
  test, = reports["TestResult"]
  assert test["constraints"]==["treat = 0"] and test["df"]==1
  assert test["df_residual"]==443 and test["is_chi2"] is False
  for k in ("statistic","p_value"):
    near(test[k],stats[k],k,rtol=1e-10,atol=0)
  for row,i in zip(reports["LincomResult"],[1,0,3],strict=True):
    e = coefficients[i]
    assert row["label"]==e["name"] and row["df_residual"]==443 and row["ci_level"]==95
    for key in ("estimate","standard_error","statistic","p_value","ci_lower","ci_upper"):
      near(row[key],e["value" if key=="estimate" else key],key,rtol=1e-9,atol=0)
  count,ss = reports["TableResult"]
  assert count==dict(headers=["observations"],rows=[[445]])
  row, = ss["rows"]
  assert ss["headers"]==["n","model_ss","residual_ss","total_ss","residual_ms","total_ms"]
  for name,x in zip(ss["headers"],row,strict=True):
    near(x,stats[name],name,rtol=1e-11,atol=0)


def check_log(reports,lines):
  fit = reports["RegressionResult"][0]
  test = reports["TestResult"][0]
  n,m,r,t,rm,tm = reports["TableResult"][1]["rows"][0]
  # Author lines 156-161. Compare the repeated model sum/mean square too.
  expected = [[n],[test["df"],test["df_residual"],test["statistic"]],[m,1,m,test["p_value"]],
    [r,443,rm,fit["r_squared"]],[fit["adjusted_r_squared"]],[t,444,tm,fit["root_mse"]]]
  for j,values in enumerate(expected,156):
    words = lines[j-1].split()
    cells = words[2:5]+[words[-1]] if j in (158,159,161) else [words[-1]]
    if j==157:
      cells = ["".join(c for c in w if c.isdigit()) for w in words[2:4]]+cells
    for x,v in zip(values,cells,strict=True):
      assert rounds(x,v),(j,x,v)
  for j,row in enumerate(reports["LincomResult"][:2],166):
    name,separator,*cells = lines[j-1].split()
    assert separator=="|" and name==("treat" if j==166 else "_cons")
    for k,v in zip(("estimate","standard_error","statistic","p_value","ci_lower","ci_upper"),cells,strict=True):
      assert rounds(row[k],v), (j,k,row[k],v)


def main(root,jsonl,output,ref):
  lines = sources(root,["nswre74_control.dta","nswre74_treated.dta","nswre74_all.asc"])
  reports = {}
  for r in records(jsonl):
    reports.setdefault(r["result_type"],[]).append(r["data"])
  assert [d["dataset"]["row_count"] for d in reports["LoadResult"]]==[260,185]
  assert reports["AppendResult"][0]["dataset"]["row_count"]==445
  key, = reports["IsidResult"]
  assert key["variables"]==["treat","file_row"] and key["unique_groups"]==445
  n = compare_summaries(reports["SummarizeResult"],ref,lines,[(86,99),(108,121),(128,141)])
  assert n==180
  check_models(reports,ref)
  check_log(reports,lines)
  actual = read_csv(output)
  assert len(actual)==445
  for i,(a,e) in enumerate(zip(actual,read_csv(ref/"rows.csv"),strict=True)):
    assert list(a)==list(e)
    assert int(a["file_row"])==1+i-260*(i>=260)
    for k in e:
      if k in ("re74","re75","re78"):
        original, = struct.unpack("!f",struct.pack("!f",float(e[k])))
        assert float(a[k])==original, (i,k)
      elif k=="fitted":
        near(float(a[k]),e[k],(i,k),rtol=1e-12,atol=0)
      else:
        assert float(a[k])==float(e[k]), (i,k)
  print("445 source keys and fitted means, 180 summary cells, 2 OLS covariance matrices, 3 contrasts, F(1,443)")
  print("All 209 printed trial entries agree within half a printed unit")


if __name__=="__main__":
  if len(sys.argv)!=5:
    raise SystemExit("usage: check_experiment.py source-directory trial.jsonl trial_predictions.csv reference")
  main(*map(Path,sys.argv[1:]))
