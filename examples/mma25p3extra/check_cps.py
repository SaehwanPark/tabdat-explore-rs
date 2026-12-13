#!/usr/bin/env python3
"""Compare all CPS rows, score diagnostics, match records and original displays."""
from itertools import groupby
from pathlib import Path
import re
from statistics import fmean,pstdev,stdev,variance
import sys

from audit_extra import compare_summaries,sources
from audit import check_fit, near, read_csv, records, rounds
from check_score_balance import check_balance, compare_logged_fit, check_log
from check_matching import check_method, check_units, check_contrasts

SIZE = 16177
SPECS = {
  "pdw02":"age_s age_s2 age_s3 edu_s edu_s2 married nodegree black hisp re74_s re75_s u74 u75 edu_re74".split(),
  "pdw99":"age_s age_s2 edu_s edu_s2 nodegree married black hisp re74_s re75_s u74 u75 edu_re74 age_s3".split(),
  "pbi02":"age_s age_s2 edu_s edu_s2 married black hisp re74_s re75_s re74_s2 re75_s2 blacku74".split(),
}
EXPORT = ("source_row treat age edu black hisp married nodegree re74 re75 re78 u74_raw u75_raw u74 u75 "
  "age2 age3 edu2 edure74 edre74age3 re742 re752 age_s age_s2 age_s3 edu_s edu_s2 edu_re74 "
  "re74_s re75_s re74_s2 re75_s2 blacku74 pdw02 pdw99 pbi02").split()
UNITS = {"age_s2":("age2",100),"age_s3":("age3",1000),"edu_s":("edu",10),
  "edu_s2":("edu2",100),"edu_re74":("edure74",1e5),"re74_s2":("re742",1e8),"re75_s2":("re752",1e8)}
SEGMENTS = [(303,440,573),(834,971,1104),(1371,1507,1638)]
DISPLAY = [589,656,721,781,1120,1187,1252,1312,1654,1721,1786,1846]


def check_export(csv,ref):
  rows = read_csv(ref/"rows.csv")
  actual = read_csv(csv)
  assert len(actual)==SIZE and list(actual[0])==EXPORT
  for j,(a,e) in enumerate(zip(actual,rows,strict=True),1):
    assert j==int(a["source_row"])==int(e["source_row"])
    assert int(float(a["treat"]))==int(j<=185)
    for k in EXPORT:
      near(float(a[k]),e[k],(j,k),rtol=1e-9 if k in SPECS else 1e-13,atol=0)
    near(float(a["pdw02"]),a["pdw99"],(j,"permutation"),rtol=1e-10,atol=0)
  return rows


def check_comparisons(data,ref,lines):
  groups = groupby(read_csv(ref/"contrasts.csv"),key=lambda r:r["prefix"])
  expected_order = [f"{s}_{m}" for s in SPECS for m in ("nearest","r4","kernel","strata")]
  gaps = set()
  for n,b,(prefix,group),key in zip(DISPLAY,data,groups,expected_order,strict=True):
    assert prefix==key
    e = list(group)
    check_method(b,e[0],ref,prefix,initial=5,final=14 if prefix.startswith("pbi") else 13)
    check_units(b,ref,prefix,size=SIZE)
    check_contrasts(b,e)
    nt,nc,point,se,ratio = lines[n-1].split()
    assert [int(nt),int(nc)]==[b["matched_treated"],b["matched_controls"]]
    historical = b[e[-1]["law"]]
    for label,value in zip(["difference","fixed_weight_se","difference_over_se"],[point,se,ratio],strict=True):
      if value==".":
        assert historical[label] is None
      elif not rounds(historical[label],value):
        gaps.add((key,label))
        print(key,label,historical[label],value)
  assert not gaps, gaps
  print("12 matches, 15 contrasts, 194124 unit records, 52 numeric displays and 8 blanks")


def probe_fit(fit,name,ref,body):
  steps = read_csv(ref/f"{name}_probe_iterations.csv")
  assert len(steps)==9
  for i,(row,(step,value)) in enumerate(zip(steps,re.findall(
      r"Iteration (\d+):\s+log likelihood =\s*(\S+)",body),strict=True)):
    assert i==int(row["step"])==int(step) and rounds(float(row["log_likelihood"]),value)
  assert f'note: {steps[-1]["small"]} failures and 0 successes completely determined' in body
  ll = float(steps[-1]["log_likelihood"])
  model = dict(fit,log_likelihood=ll,likelihood_ratio=2*(ll-fit["null_log_likelihood"]),
    mcfadden_r_squared=1-ll/fit["null_log_likelihood"])
  model["coefficients"] = [{k:(v if k=="name" else float(v)) for k,v in r.items()}
    for r in read_csv(ref/f"{name}_probe_coefficients.csv")]
  return compare_logged_fit(model,body,overrides=UNITS)


def probe_balance(balance,name,ref,body):
  p = [float(r["probability"]) for r in read_csv(ref/f"{name}_probe_scores.csv")]
  assert len(p)==SIZE
  lo,hi = min(p[:185]),max(p[:185])
  x = sorted(v for v in p if not balance["common_support"] or lo<=v<=hi)
  assert len(x)==balance["controls"]+185
  mu = fmean(x)
  scale = pstdev(x)
  z = [(v-mu)/scale for v in x]
  def type_two(pct):
    k,r = divmod(pct*len(x),100)
    return x[k] if r else (x[k-1]+x[k])/2
  s = dict(mean=mu,standard_deviation=stdev(x),variance=variance(x),
    kurtosis=fmean(v**4 for v in z),skewness=fmean(v**3 for v in z),
    smallest=x[:4],largest=x[-4:],type_2=list(map(type_two,balance["summary"]["percentiles"])))
  shadow = dict(balance,treated_minimum=lo,treated_maximum=hi,summary=s)
  return check_log(shadow,body,strict=False)


DW_GAPS = {"nodegree.confidence_lower","hisp.confidence_lower","u74.standard_error"}
BI_GAPS = set("""_cons.standard_error _cons.confidence_lower _cons.confidence_upper
  age.value age.standard_error age.confidence_lower age.confidence_upper age2.confidence_upper
  edu.value edu.standard_error edu.confidence_lower edu2.standard_error edu2.confidence_lower
  edu2.confidence_upper married.standard_error married.confidence_lower married.confidence_upper
  black.standard_error black.statistic black.confidence_lower black.confidence_upper
  hisp.standard_error hisp.confidence_lower hisp.confidence_upper re752.p_value re752.confidence_lower
  blacku74.standard_error blacku74.confidence_lower blacku74.confidence_upper log_likelihood""".split())


def check_designs(data,rows,ref,lines):
  snapshots, = data["EstimateTableResult"]
  all_balances = iter(data["PsBalanceResult"])
  for key in ["BinaryLogitResult","EstimateStoreResult","PredictionResult"]:
    assert len(data[key])==3
  assert len(snapshots["models"])==3
  for i,(name,terms) in enumerate(SPECS.items()):
    fit = data["BinaryLogitResult"][i]
    snapshot = snapshots["models"][i]
    check_fit(name,fit,snapshot,ref,size=SIZE,predictors=terms,snapshot=name[1:])
    assert data["EstimateStoreResult"][i]==dict(estimator="logit",name=name[1:],stored_count=i+1)
    first,second,last = SEGMENTS[i]
    for common,start,stop in [(True,first,second),(False,second,last)]:
      balance = next(all_balances)
      check_balance(balance,rows,ref,name,common,size=SIZE,predictors=terms,initial=5)
      body = "\n".join(lines[start-1:stop-1])
      differences = compare_logged_fit(fit,body,overrides=UNITS)
      assert set(differences)==(BI_GAPS if name=="pbi02" else DW_GAPS)
      gaps = check_log(balance,body,strict=False)
      # The two support limits and first of the four largest scores are
      # outside display precision for BI02. Block labels have their own gate.
      targets = ([0,1,12] if common else [10]) if name=="pbi02" else []
      assert [j for j,_,_ in gaps]==targets, (name,common,gaps)
      if name=="pbi02" and common:
        table = body.split("of pscore  |")[1]
        assert table.splitlines()[2].split()[0]=="0" and balance["blocks"][0]["lower"]>0
      assert not probe_fit(fit,name,ref,body)
      assert not probe_balance(balance,name,ref,body)
  assert next(all_balances,None) is None


def main(root,jsonl,output,ref):
  lines = sources(root,["nswre74_treated.dta","propensity_cps.dta","propensity_cps.asc"])
  rows = check_export(output,ref)
  data = {}
  for row in records(jsonl):
    data.setdefault(row["result_type"],[]).append(row["data"])
  assert data["IsidResult"][0]["unique_groups"]==SIZE
  assert compare_summaries(data["SummarizeResult"],ref,lines,[(209,228),(237,256),(263,282)])==255
  check_comparisons(data["PsMatchResult"],ref,lines)
  check_designs(data,rows,ref,lines)
  print("255 summary cells, 48531 scores, 619 covariance cells, 66 occupied block rows")
  print("Converged results: 480/552 logit displays and 134/138 score displays agree")
  print("Separate diagnostic: all printed logit and score cells, including the 54 iteration entries")


if __name__=="__main__":
  if len(sys.argv)!=5:
    raise SystemExit("usage: check_cps.py source-directory cps.jsonl cps_scores.csv reference")
  main(*map(Path,sys.argv[1:]))
