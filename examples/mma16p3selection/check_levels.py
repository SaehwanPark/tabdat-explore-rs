#!/usr/bin/env python3
"""Verify the source comparisons and the exact Gaussian level means independently."""
from pathlib import Path
import subprocess
import sys
import tempfile

import check_reference as base
import check_twopart as part

HERE = Path(__file__).resolve().parent
OUTPUT = "rand_levels.csv"
N, POSITIVE = part.N, part.POSITIVE
FULL = ["MED", "pMEDall2part", "pMEDallhml", "pMEDallh2s",
        "DMED", "probsel2part", "probselhml", "probselh2s"]
POS = ["MED", "pMEDpos2part", "pMEDposhml", "pMEDposh2s"]
EXACT_POS = ["MED", "pMEDpos2part", "ml_positive", "ts_positive"]
EXACT_ALL = ["MED", "pMEDall2part", "ml_all", "ts_all"]


def compare_fits(ml, ts, rows, gates):
  selected = [i for i,r in enumerate(rows) if float(r["DMED"]) == 1]
  assert len(selected) == POSITIVE
  assert ml["samples"]["selection"]["retained_indices"] == ts["selection_sample"]["retained_indices"] == list(range(N))
  assert ml["samples"]["outcome"]["retained_indices"] == ts["selected_sample"]["retained_indices"] == selected
  assert ml["samples"]["selected_selection_indices"] == selected
  for f in (ml,ts):
    assert f["identification_warning"] and f["excluded_selection_predictors"] == []
    assert f["observation_count"] == N and f["selected_count"] == POSITIVE and f["unselected_count"] == N-POSITIVE
    assert f["predictors"] == f["selection_predictors"] == part.TERMS
    assert f["selection_outcome"] == "DMED" and f["outcome"] == "LNMED"
  assert ts["joint_log_likelihood"] is None
  assert ml["optimizer"]["converged"]
  assert max(ml["optimizer"][k] for k in ("max_abs_scaled_score", "max_abs_scaled_step")) <= 1e-11
  for equation in ["outcome","selection"]:
    key = "heckman_ml_"+equation
    base.compare_vector(ml["estimates"][equation],gates,key+"_value",key+"_standard_error",1e-9)
  base.compare_matrix(ml["covariance_matrix"],gates,"heckman_ml_covariance",38,2e-10)
  for i,key in enumerate(["lnsigma","athrho"]):
    term = ml["estimates"]["ancillary"][i]
    assert term["name"] == key
    part.near(term["value"],base.quantity(gates,"heckman_ml_"+key),1e-9)
  for field,key in [("joint","loglikelihood"),("independent","independent_loglikelihood"),
                    ("independence_lr_chi_square","independence_lr")]:
    part.near(ml["likelihood"][field],base.quantity(gates,"heckman_ml_"+key),1e-7)
  base.compare_vector(ts["selection_coefficients"],gates,"probit_value","probit_standard_error")
  base.compare_vector(ts["coefficients"],gates,"heckman_twostep_outcome_value","heckman_twostep_outcome_standard_error")
  base.compare_matrix(ts["selection_covariance_matrix"],gates,"probit_covariance",18,1e-8)
  base.compare_matrix(ts["covariance_matrix"],gates,"heckman_twostep_outcome_covariance",19,1e-8)
  for key in ["sigma","rho","lambda"]:
    part.near(ml[key]["value"],base.quantity(gates,"heckman_ml_"+key),1e-9)
    actual = ts[key] if key != "lambda" else ts["coefficients"][-1]["value"]
    part.near(actual,base.quantity(gates,"heckman_twostep_"+key),1e-8)


def compare_points(actual, gold):
  assert len(actual) == len(gold) == N
  for native, expected in zip(actual,gold,strict=True):
    assert native["source_row"] == expected["source_row"]
    for p,s in [("ml","hml"),("ts","h2s")]:
      for name in ["log_xb","log_cond","mills","pr","log_contribution","sigma","positive","all"]:
        key = p+"_"+name
        part.near(native[key],expected[key],1e-9,1e-12)
      for name in ["ystar","ypos","invmill","probsel","yall","pMEDpos","pMEDall"]:
        key = name+s
        part.near(native[key],expected[key],1e-10,1e-14)
      conditional = float(native[p+"_positive"])
      probability = float(native[p+"_pr"])
      assert conditional > 0 and 0 < probability <= 1
      part.near(native[p+"_all"],probability*conditional,1e-11,1e-14)


def panels():
  for start,s in [(25,"hml"),(40,"h2s")]:
    full = ["MED","pMEDall"+s,"DMED","probsel"+s]
    yield start, "sum", [v+s for v in ("ystar","ypos","invmill","probsel","yall")], False
    yield start+1, "sum", ["LNMED","ypos"+s,"MED","pMEDpos"+s], True
    # Both correlation calls in the original program use the two-part value.
    yield start+2, "corr", ["LNMED","ypos"+s,"MED","pMEDpos2part"], True
    yield start+3, "sum", full, False
    yield start+4, "corr", full, False
  for i,names,condition in [(45,POS,True),(47,FULL,False),(49,EXACT_POS,True),(51,EXACT_ALL,False)]:
    yield i, "sum", names, condition
    yield i+1, "corr", names, condition


def compare_panels(events, ref, log):
  differences = []
  checked = 0
  for i,cmd,names,positive in panels():
    result = events[i]["data"]
    n = POSITIVE if positive else N
    prefix = "-".join(names)
    if cmd == "sum":
      assert events[i]["result_type"] == "SummarizeResult"
      part.check_summary(result,names,base.read_csv(ref/(prefix+"-summary.csv")),n)
    else:
      assert events[i]["result_type"] == "CorrelateResult"
      part.check_matrix(result,names,base.read_csv(ref/(prefix+"-cor.csv")),n)
    if i < 49:
      total,misses = part.source_panel(log,cmd,names,n,result," if MED > 0" if positive else "")
      checked += total
      differences.extend((i,*entry) for entry in misses)
  # Pin the discrepancy set instead of widening the historical rounding gate.
  known = [
    (25,"ystarhml",3,".9570364",0.9570367336273193),
    (26,"pMEDposhml",3,"42.00053",42.00052261352539),
    (28,"pMEDallhml",3,"8.814864",8.814863204956055),
    (28,"pMEDallhml",4,"3503.564",3503.5634765625),
    (45,"pMEDposhml",3,"42.00053",42.00052261352539),
    (47,"pMEDallhml",3,"8.814864",8.814863204956055),
    (47,"pMEDallhml",4,"3503.564",3503.5634765625),
  ]
  assert checked == 276 and differences == known, (checked,differences)


def main(binary, source):
  with tempfile.TemporaryDirectory() as directory:
    work = Path(directory)
    gates = part.prepare(work,source)
    ref = work/"levels"
    subprocess.run(["Rscript","--vanilla",HERE/"reference_levels.R","two_part/values.csv",
                    "quantities.csv",ref],cwd=work,check=True)
    events,screen,rows = part.run(work,binary,"levels.td",OUTPUT)
    assert len(events) == 54
    assert (work/"text"/part.OUTPUT).read_bytes() == (work/"json"/part.OUTPUT).read_bytes()
    assert events[15]["result_type"] == "HeckmanMlResult"
    assert events[30]["result_type"] == "HeckmanTwoStepResult"
    for start in (15,30):
      assert all(e["result_type"] == "PredictionResult" for e in events[start+1:start+9])
      assert events[start+9]["result_type"] == "SqlCreateResult"
    part.check_inputs(work,rows)
    part.check_fits(gates,events[2]["data"],events[5]["data"])
    gold = base.read_csv(ref/"levels.csv")
    part.check_points(rows,gold,events[5]["data"])
    compare_fits(events[15]["data"],events[30]["data"],rows,gates)
    compare_points(rows,gold)
    compare_panels(events,ref,(work/"mma16p3selection.txt").read_text())
    for token in ["0.1731","0.1773","ml_positive","ts_positive","ml_all","ts_all",
                  "Pearson correlation  N = 5574","expcond and expall"]:
      assert token in screen,token
  print("Checked all 22,296 original-scale means against 11,148 R integrals.")
  print("Verified 18 panels. Of 276 printed numbers, 269 agree and seven differences involve four ML extrema.")


if __name__ == "__main__":
  if len(sys.argv) != 3:
    raise SystemExit("usage: check_levels.py binary author_folder")
  main(*(Path(p).resolve() for p in sys.argv[1:]))
