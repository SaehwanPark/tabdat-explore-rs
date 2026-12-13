#!/usr/bin/env python3
"""Reproduce the CPS comparison stream and audit equivalent designs."""
from pathlib import Path
import sys

from check_cps import DISPLAY, SIZE, SPECS
from audit_extra import sources
from audit import near, records
from check_bootstrap import B, COUNTS, LAWS, check_native, check_tables, check_text, indices, write_draws

METHODS = dict(nearest=dict(kind="nearest"), r4=dict(kind="radius",radius=0.0001),
  kernel=dict(kind="kernel",bandwidth=0.06), strata=dict(kind="strata",initial_blocks=5,alpha=0.005))
LOCATORS = dict(zip((f"{name}_{method}" for name in SPECS for method in METHODS),DISPLAY,strict=True))


def compare_permutation(left,right):
  assert left["original_blocks"]==right["original_blocks"]
  for a,b in zip(left["original_scores"],right["original_scores"],strict=True):
    near(a,b,"permuted score",atol=0,rtol=1e-10)
  order = ["intercept",*left["predictors"]]
  permuted = ["intercept",*right["predictors"]]
  assert sorted(order)==sorted(permuted)
  for j in range(B+1):
    if j:
      a,b = left["draws"][j-1],right["draws"][j-1]
      assert a["indices"]==b["indices"]
      fits = [v["refitted_logit"] for v in [a,b]]
      cells = [v["measurements"] for v in [a,b]]
    else:
      fits = [v["original_logit"] for v in [left,right]]
      cells = [[c["original"] for c in v["comparisons"]] for v in [left,right]]
    for i,term in enumerate(order):
      near(fits[0]["coefficients"][i],fits[1]["coefficients"][permuted.index(term)],(j,term),
        atol=1e-9,rtol=0)
    for m,n in zip(*cells,strict=True):
      assert all(m[k]==n[k] for k in COUNTS)
      for key in LAWS:
        if m[key] is not None:
          near(m[key],n[key],(j,key),atol=1e-8,rtol=0)


def main(root,jsonl,text,ref):
  lines = sources(root,["nswre74_treated.dta","propensity_cps.dta","propensity_cps.asc"])
  results = [r["data"] for r in records(jsonl) if r["result_type"]=="PsMatchBootstrapResult"]
  observed = {}
  for (model,terms),data in zip(SPECS.items(),results,strict=True):
    observed.update(check_native(model,data,ref,indices(SIZE),size=SIZE,terms=terms,variants=METHODS))
  compare_permutation(*results[:2])
  check_text(text,results,methods=12,distributions=15)
  assert not any(s.lower().startswith(". set seed ") for s in lines)
  assert check_tables(lines,observed,LOCATORS,SIZE)==(2400,set(),set())
  print("Checked 3 x 3235400 ordered positions, 603 logits, 2412 match records and 3015 differences")
  print("Same draws and equivalent predictions for DW02 and DW99. Fifteen descriptive distributions.")
  print("All 12 historical point comparisons, 2400 usable, 24 normal endpoints and 12 ratios checked.")


if __name__=="__main__":
  if len(sys.argv)==3 and sys.argv[1]=="--draws":
    write_draws(Path(sys.argv[2]),SIZE)
  elif len(sys.argv)==5:
    main(*map(Path,sys.argv[1:]))
  else:
    raise SystemExit("usage: check_cps_bootstrap.py --draws draws.txt | source-directory results.jsonl results.txt reference")
