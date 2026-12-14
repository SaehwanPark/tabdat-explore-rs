#!/usr/bin/env python3
"""Audit the NSW/PSID with-replacement rows from independently fitted R scores."""
from collections import Counter
from itertools import groupby
from math import fsum
from pathlib import Path
import sys

from audit import N, check_fit, check_rows, near, read_csv, records, rounds
from check_matching import check_contrasts, check_method, check_units

MODELS = ["p_raw","p_corrected","p_raw_int","p_corrected_int"]
EXTRA = ["u74hisp_source","u74black_source","re74_re75"]
TERMS = "age_s age_s2 educ_s educ_s2 marr nodegree black hisp re74_s re74_s2 re75_s re75_s2".split()
# Dehejia and Wahba (2002), Table 3, in MMA Table 25.7 order.
# Distinct controls, difference, historical bootstrap SE, comparison means.
COLUMNS = "p_raw age educ black hisp nodegree marr re74 re75 u74_source u75_source".split()
STUDY = [
  (56,1890,1202,"0.70 24.81 10.72 0.78 0.09 0.53 0.14 2206 1801 0.54 0.69"),
  (2021,1824,1187,"0.70 24.98 10.74 0.79 0.09 0.53 0.13 2398 1882 0.53 0.69"),
  (337,1973,1191,"0.70 24.92 10.73 0.78 0.09 0.53 0.14 2228 1763 0.54 0.70"),
  (193,1928,1196,"0.70 24.83 10.72 0.78 0.09 0.53 0.14 2247 1778 0.54 0.69"),
  (85,1893,1198,"0.70 24.85 10.72 0.78 0.09 0.53 0.13 2216 1819 0.54 0.69"),
]


def check_study(matches,rows):
  p = [float(r["p_raw"]) for r in rows]
  minimum = min(x for x,r in zip(p,rows,strict=True) if r["treat"]=="1")
  assert sum(x<minimum for x in p)==1254
  assert sum(minimum<=x<0.05 and r["treat"]=="0" for x,r in zip(p,rows,strict=True))==1007
  tied_sets = Counter(tuple(j+1 for j in u["control_indices"]) for u in matches[20]["observations"]
    if u["treated"] and u["partners"]>1)
  assert tied_sets=={(491,492):2,(497,498):16,(815,825,886):1}
  assert all(float(rows[j-1]["re78"])==0 for tied in tied_sets for j in tied)
  print("Method      Treated Controls Fallback     Earnings   Paper   Historical SE")
  for i,(controls,estimate,se,means) in enumerate(STUDY):
    b,split = matches[i],matches[i+20]
    assert (b["matched_treated"],b["matched_controls"]) == (185,controls)
    assert b["selected_controls"]==2490 and b["selected_treated"]==185
    assert b.get("fallback_treated")==[None,139,162,166,168][i]
    assert b["pairs"]==[185,2244,466,322,214][i]
    value = b["equal_treated"]["difference"]
    assert rounds(value,str(estimate))
    units = b["observations"]
    for field,display in zip(COLUMNS,means.split(),strict=True):
      mean = fsum(float(r[field])*u["weight"] for u,r in zip(units,rows,strict=True) if not u["treated"])
      assert rounds(mean,display), (i,field,mean,display)
    assert split["matched_controls"]==[60,2022,338,194,88][i]
    near(split["equal_treated"]["difference"],value,"split ties",atol=1e-10,rtol=0)
    for a,s in zip(units,split["observations"],strict=True):
      if not a["treated"]:
        continue
      links = s["control_indices"]
      if not i or a["nearest_fallback"]:
        assert a["control_indices"]==links[:1] and a["nearest_candidates"]==len(links)
        assert len({rows[j]["re78"] for j in links})==1
      else:
        assert a["control_indices"]==links
    if i:
      drop = matches[i+24]
      assert drop["matched_treated"]+b["fallback_treated"]==185
      for a,d in zip(units,drop["observations"],strict=True):
        if a["treated"]:
          assert a["nearest_fallback"] is (d["status"]=="unmatched")
          if not a["nearest_fallback"]:
            assert a["control_indices"]==d["control_indices"]
    label = str(b["method"].get("radius","nearest"))
    print(f"{label:10s} {185:8d} {controls:8d} {b.get('fallback_treated','-'):>8} "
      f"{value:12.3f} {estimate:7d} {se:15d}")
  print("Five counts, five estimates and 55 weighted means agree. Historical SEs are labels only.")


def main(source,result,output,ref):
  data = records(result)
  assert [r["result_type"] for r in data] == [
    "LoadResult","IsidResult","TableResult","SqlCreateResult","TableResult","SqlCreateResult",
    *(["BinaryLogitResult","EstimateStoreResult","PredictionResult"]*4),
    "EstimateTableResult","ExportResult",*(["PsMatchResult"]*29)]
  rows = check_rows(source,output,ref,MODELS,extra=EXTRA)
  assert data[2]["data"] == data[4]["data"] == {"headers":["observations"],"rows":[[N]]}
  assert data[19]["data"]["path"]=="study_scores.csv"
  for i,(name,model) in enumerate(zip(MODELS,data[18]["data"]["models"],strict=True)):
    flags = [x+("_source" if name.startswith("p_raw") else "") for x in ("u74","u75","u74hisp")]
    fit,save,pred = [row["data"] for row in data[6+3*i:9+3*i]]
    check_fit(name,fit,model,ref,predictors=TERMS+flags,intercept=name.endswith("_int"))
    assert save==dict(name="dw"+name[1:],estimator="logit",stored_count=i+1)
    assert pred["dataset"]["columns"][-1]["name"]==name and pred["dataset"]["row_count"]==N
  matches = [r["data"] for r in data[20:]]
  groups = groupby(read_csv(ref/"contrasts.csv"),key=lambda r:r["prefix"])
  for i,(b,(key,expected)) in enumerate(zip(matches,groups,strict=True)):
    contrasts = list(expected)
    ties = "first" if i<20 else "all" if i<25 else None
    check_method(b,contrasts[0],ref,key,common=False,ties=ties)
    check_units(b,ref,key)
    check_contrasts(b,contrasts)
  print(f"Checked 29 matches, 53 contrasts, {N*29:,} records and {sum(b['pairs'] for b in matches):,} links")
  check_study(matches,rows)


if __name__=="__main__":
  if len(sys.argv)!=5:
    raise SystemExit("expected nswpsid.da1 study.jsonl study_scores.csv reference")
  main(*map(Path,sys.argv[1:]))
