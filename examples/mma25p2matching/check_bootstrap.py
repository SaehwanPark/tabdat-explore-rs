#!/usr/bin/env python3
"""Generate a separate draw stream or check native JSONL and the historical log."""
from decimal import Decimal
from pathlib import Path
from statistics import fmean, quantiles, stdev
import sys

from audit import LOG, N, SOURCE, TERMS, near, read_csv, read_pinned, records, rounds
from check_matching import LOG_ROWS, MODELS

sys.path.insert(0, str(Path(__file__).resolve().parents[1]/"mma26p1melogit"))
from verify_measurement_error import Xoshiro256PlusPlus

B = 200
SEED = 10101
RNG = "xoshiro256++/splitmix64/u64-rejection-v1"
COUNTS = ["selected_treated","selected_controls","matched_treated","matched_controls","pairs"]
LAWS = ["equal_treated","pair_frequency"]


def indices(n=N, reps=B, seed=SEED):
  rng = Xoshiro256PlusPlus(seed)
  limit = ((1<<64)-1)//n*n
  for _ in range(reps):
    draw = []
    while len(draw)<n:
      value = rng.next_u64()
      if value<limit:
        draw.append(value%n)
    yield draw


def write_draws(path, size=N):
  with path.open("x") as out:
    for draw in indices(size):
      print(*(i+1 for i in draw),file=out)


def methods(model):
  result = {"nearest":dict(kind="nearest")}
  for j in range(3,6):
    result[f"r{j}"] = dict(kind="radius",radius=10**(-j))
  result["kernel"] = dict(kind="kernel",bandwidth=0.06)
  if model!="p02extra":
    result["strata"] = dict(kind="strata",initial_blocks=5 if model=="p02" else 200,alpha=0.005)
  return result


def check_fit(logit, reference, terms, b):
  assert int(reference["replicate"])==b
  assert 1<=logit["iterations"]<=100
  for key in ["max_abs_scaled_score","max_abs_scaled_newton_step"]:
    assert 0<=logit[key]<=1e-10, (b,key,logit[key])
  near(logit["log_likelihood"],reference["log_likelihood"],b,atol=1e-9,rtol=0)
  for term,coef in zip(["intercept",*terms],logit["coefficients"],strict=True):
    near(coef,reference[term],(term,b),atol=1e-9,rtol=0)


def check_measurement(actual, expected, name, b):
  assert int(expected["replicate"])==b and expected["method"]==name
  for key in COUNTS:
    assert type(actual[key]) is int and actual[key]==int(expected[key]), (b,key,actual,expected)
  for law in LAWS:
    if expected[law]:
      near(actual[law],expected[law],(name,law,b),atol=5e-8,rtol=0)
    else:
      assert actual[law] is None and not name.startswith("r")


def check_spread(actual, observed, values, prefix):
  avg,sd = fmean(values),stdev(values)
  q = quantiles(values,n=40,method="inclusive")
  for key,v in dict(mean=avg,bias=avg-observed,sample_sd=sd,original_over_sd=observed/sd,
      p025=q[0],p975=q[-1]).items():
    near(actual[key],v,(prefix,key),atol=5e-8 if key!="original_over_sd" else 1e-10,rtol=0)


def check_native(model, data, ref, draws, *, size=N, terms=None, variants=None):
  if terms is None:
    terms = TERMS[model]
  if variants is None:
    variants = methods(model)
  assert data["predictors"]==terms and data["outcome"]=="re78" and data["treatment"]=="treat"
  assert data["candidate_rows"]==size and data["complete_indices"]==list(range(size))
  assert data["estimator"]=="iid_pairs_matching_descriptive" and data["common_support"] is True
  assert data["seed"]==str(SEED) and data["rng"]==RNG and data["draw_index_base"]==0
  assert data["replications"]==B and data["sd_denominator"]==B-1 and data["quantile_method"]=="type_7"
  rows = read_csv(ref/f"{model}_original.csv")
  assert len(rows)==size
  for j,(x,p) in enumerate(zip(rows,data["original_scores"],strict=True),1):
    assert int(x["source_row"])==j
    near(p,x["probability"],(model,j),atol=0)
  blocks = None if "strata" not in variants else [int(x["block"]) for x in rows]
  assert data["original_blocks"]==blocks
  fits = read_csv(ref/f"{model}_fits.csv")
  expected = read_csv(ref/f"{model}_matches.csv")
  assert len(fits)==B+1 and len(expected)==len(variants)*(B+1)
  check_fit(data["original_logit"],fits[0],terms,0)
  observed = {}
  for j,((name,method),c) in enumerate(zip(variants.items(),data["comparisons"],strict=True)):
    prefix = f"{model}_{name}"
    assert c["method"]==method and c["fixed_scores_and_blocks"] is (name=="strata")
    check_measurement(c["original"],expected[j],name,0)
    for law in LAWS:
      if expected[j][law]:
        base = float(expected[j][law])
        values = [float(m[law]) for m in expected[j+len(variants)::len(variants)]]
        check_spread(c[law],base,values,(prefix,law))
      else:
        assert c[law] is None
    observed[prefix] = c["original"]
  for b,(d,draw) in enumerate(zip(data["draws"],draws,strict=True),1):
    assert d["indices"]==draw, (b,"draw order")
    check_fit(d["refitted_logit"],fits[b],terms,b)
    for j,(name,m) in enumerate(zip(variants,d["measurements"],strict=True)):
      check_measurement(m,expected[b*len(variants)+j],name,b)
  return observed


def window(printed):
  x = Decimal(printed)
  h = Decimal(5).scaleb(x.as_tuple().exponent-1)
  return x-h,x+h


def overlap(printed,lo,hi):
  a,b = window(printed)
  return a<=hi and b>=lo


def check_tables(lines,observed,locators,size):
  """Check printed identities. No historical vector of draws is supplied."""
  assert set(observed)==set(locators)
  point_gaps, changed, usable = set(),set(),0
  # R qt(.975, c(198,199)) with extra printed digits.
  critical = {199:Decimal("1.972017477836313"),200:Decimal("1.971956544251752")}
  for name,analytic in locators.items():
    method = name.split("_")[1]
    index = analytic-1+(23 if method=="strata" else 26)
    tag,bar,b,point,bias,sd,lower,upper,normal = lines[index].split()
    assert (tag,bar,normal)==(dict(nearest="attnd",kernel="attk",strata="atts").get(method,"attr"),"|","(N)")
    assert lines[index-6].split()[-1]==str(size) and lines[index-5].split()[-1]=="200"
    b = int(b)
    assert b==(199 if name in ("p02_r5","p99_r5") else 200)
    usable += b
    assert Decimal(bias).is_finite()
    l,h = window(point)
    s,t = window(sd)
    assert s>0 and overlap(lower,l-critical[b]*t,h-critical[b]*s),name
    assert overlap(upper,l+critical[b]*s,h+critical[b]*t),name
    for j,kind in [(1,"(P)"),(2,"(BC)")]:
      bar,left,right,label = lines[index+j].split()
      assert bar=="|" and label==kind and Decimal(left)<=Decimal(right)
    tr,co,est,se,ratio = lines[index+(18 if tag=="attnd" else 17)].split()
    analytic_cells = lines[analytic-1].split()
    assert [tr,co]==analytic_cells[:2] and overlap(est,l,h) and overlap(se,s,t),name
    if est!=analytic_cells[2]:
      changed.add(name)
    bounds = [x/y for x in (l,h) for y in (s,t)]
    assert overlap(ratio,min(bounds),max(bounds)),name
    m = observed[name]
    assert int(tr)==m["matched_treated"]
    if name=="p99_strata":
      assert int(co)==1233 and m["matched_controls"]==778
    else:
      assert int(co)==m["matched_controls"]
    native = m["pair_frequency" if tag=="attr" else "equal_treated"]
    if not rounds(native,est):
      point_gaps.add(name)
      print(f"{name} historical {est}, native {native:.10f}")
  return usable,changed,point_gaps


def historical(lines,observed):
  assert sum(s.strip()==". set seed 10101" for s in lines)==17
  usable,changed,point_gaps = check_tables(lines,observed,LOG_ROWS,N)
  assert usable==3398 and changed=={"p02_r3","p02extra_r3"}
  assert point_gaps=={"p02_r3","p02extra_r3","p02extra_r5"}
  print("Historical log: 17 tables, 3398 usable of 3400 requested, 34 normal-reference endpoints")
  print("14 compact estimates agree directly. Three radius displays and DW99 strata counts differ.")


def check_text(text,results, *, methods=17, distributions=26):
  lines = text.read_text().splitlines()
  assert lines.count(f"Replications {B}   seed {SEED}   {RNG}")==len(results)
  assert sum("can fail for nearest-neighbor inference" in line for line in lines)==3
  counts = [line for line in lines if line.startswith("Original matches")]
  cells = [line for line in lines if line.startswith(("Equal treated","Pair frequency","  SD "))]
  assert len(counts)==methods and len(cells)==2*distributions
  for b in results:
    assert "Assignment logit with intercept   "+" ".join(b["predictors"]) in lines
    for c in b["comparisons"]:
      m = c["original"]
      assert counts.pop(0)==("Original matches   treated {matched_treated}/{selected_treated}   "
        "controls {matched_controls}/{selected_controls}   pairs {pairs}").format(**m)
      for law,label in zip(LAWS,["Equal treated","Pair frequency"],strict=True):
        if c[law] is None:
          continue
        first = cells.pop(0).split()
        second = cells.pop(0).split()
        assert first[:2]==label.split() and first[2::2]==["observed","mean","bias"]
        assert second[::2]==["SD","observed/SD","p2.5","p97.5"]
        values = [m[law], *(c[law][k] for k in ["mean","bias","sample_sd","original_over_sd","p025","p975"])]
        for v,printed in zip(values,first[3::2]+second[1::2],strict=True):
          assert rounds(v,printed), (law,v,printed)
  assert not cells and not counts


def main(source, log, jsonl, text, ref):
  read_pinned(source,SOURCE)
  results = [r["data"] for r in records(jsonl) if r["result_type"]=="PsMatchBootstrapResult"]
  draws = list(indices())
  observed = {}
  for model,data in zip(MODELS,results,strict=True):
    observed.update(check_native(model,data,ref,draws))
  check_text(text,results)
  print("Native: 3 x 535000 ordered row draws, 603 logits, 3417 match records, 5226 differences, 26 distributions")
  historical(read_pinned(log,LOG),observed)


if __name__=="__main__":
  if len(sys.argv)==3 and sys.argv[1]=="--draws":
    write_draws(Path(sys.argv[2]))
  elif len(sys.argv)==6:
    main(*map(Path,sys.argv[1:]))
  else:
    raise SystemExit("usage: check_bootstrap.py --draws draws.txt | nswpsid.da1 mma25p2matching.txt bootstrap.jsonl bootstrap.txt reference")
