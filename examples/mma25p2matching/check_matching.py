#!/usr/bin/env python3
"""Audit source-order matches, contrasts, uncertainty limits and compact log rows."""
from itertools import groupby
from pathlib import Path
import sys

from audit import LOG, N, check_fit, check_rows, near, read_csv, read_pinned, records, rounds

LOG_ROWS = {
  "p02extra_nearest":567, "p02_nearest":635,
  "p02extra_r3":704, "p02_r3":770, "p02extra_r4":838, "p02_r4":904,
  "p02extra_r5":972, "p02_r5":1038, "p02_strata":1102,
  "p02extra_kernel":1164, "p02_kernel":1227, "p99_nearest":1839,
  "p99_r3":1908, "p99_r4":1976, "p99_r5":2044, "p99_strata":2108,
  "p99_kernel":2171,
}
MODELS = ["p02","p02extra","p99"]


def number(value, expected, key):
  if expected == "":
    assert value is None, (key,value)
  elif key in ("weight","frequency_weight","largest_control_share","p_value"):
    near(value,expected,key,atol=0)
  elif key in ("nearest_gap","treated_minimum","treated_maximum","lower","upper","midpoint"):
    near(value,expected,key,atol=5e-13,rtol=1e-11)
  else:
    near(value,expected,key,atol=1e-9,rtol=1e-10)


def radius_method(b):
  return b["method"]["kind"] in {"radius","radius_with_nearest_fallback"}


def check_units(b, ref, prefix, *, size=N):
  expected = read_csv(ref/(prefix+"_units.csv"))
  assert b["candidate_rows"] == size and b["complete_indices"] == list(range(size))
  assert len(expected) == size
  links = radius_method(b) or b["method"]["kind"] in {"nearest","nearest_first"}
  if b["method"]["kind"]=="radius_with_nearest_fallback":
    assert b["fallback_treated"] == sum(r["nearest_fallback"]=="1" for r in expected)
  else:
    assert "fallback_treated" not in b
  sides = [0,0]
  weights = [0.,0.]
  frequencies = [0.,0.]
  for j,(a,e) in enumerate(zip(b["observations"],expected,strict=True)):
    assert a["treated"] is bool(int(e["treated"])) and a["status"] == e["status"], (prefix,j)
    assert a["partners"] == int(e["partners"])
    for field,kind in (("nearest_fallback",bool),("nearest_candidates",int)):
      if e.get(field):
        assert type(a[field]) is kind and a[field]==kind(int(e[field]))
      else:
        assert field not in a
    assert a["block"] == (int(e["block"]) if e["block"] else None)
    for key in ("weight","frequency_weight","nearest_gap","control_mean"):
      number(a[key],e[key],key)
    ix = [int(i) for i in e["control_indices"].split()] if links and a["treated"] else None
    assert a["control_indices"] == ix, (prefix,j)
    if ix is not None:
      assert len(ix) == a["partners"]
    side = int(a["treated"])
    sides[side] += a["partners"]
    weights[side] += a["weight"]
    frequencies[side] += a["frequency_weight"] or 0.
  assert sides == [b["pairs"],b["pairs"]]
  for s in (0,1):
    near(weights[s],1,"weight mass",atol=1e-12,rtol=0)
    near(frequencies[s],int(radius_method(b)),"frequency mass",atol=1e-12,rtol=0)


def check_method(b, e, ref, prefix, *, initial=None, final=None, common=True, ties=None):
  model,method = e["model"], e["method"]
  assert b["outcome"] == "re78" and b["score"] == model and b["treatment"] == "treat"
  assert b["common_support"] is common and b["detail"] is False
  expected = {"kind":method}
  if method == "radius":
    expected["radius"] = float(e["radius"])
    if ties:
      expected.update(kind="radius_with_nearest_fallback",ties=ties)
  if method=="nearest" and ties=="first":
    expected["kind"] = "nearest_first"
  if method == "kernel":
    expected["bandwidth"] = 0.06
  if method == "strata":
    if initial is None:
      initial = 5 if model=="p02" else 200
    expected.update(initial_blocks=initial, alpha=0.005)
  assert b["method"] == expected
  for k in ("selected_controls","selected_treated","matched_treated","matched_controls","pairs"):
    assert b[k] == int(e[k]), (prefix,k)
  for k in ("treated_minimum","treated_maximum"):
    number(b[k],e[k],k)
  table = b["stratification"]
  if method != "strata":
    assert table is None
    return
  if final is None:
    final = 7 if model=="p02" else 200
  assert table["final_intervals"] == final
  for cut,r in zip(table["splits"],read_csv(ref/(prefix+"_splits.csv")),strict=True):
    for k in ("lower","upper","midpoint","p_value"):
      number(cut[k],r[k],k)
  for cell,r in zip(table["blocks"],read_csv(ref/(prefix+"_blocks.csv")),strict=True):
    for k in ("index","treated","controls"):
      assert cell[k] == int(r[k]), (prefix,k)
    for k in ("lower","upper","treated_mean","control_mean","difference","fixed_weight_se"):
      number(cell[k],r[k],k)


def check_contrasts(b,rows):
  radius = radius_method(b)
  assert (b["pair_frequency"] is not None) == radius
  assert [r["law"] for r in rows] == (["equal_treated","pair_frequency"] if radius else ["equal_treated"])
  for row in rows:
    c = b[row["law"]]
    for k in ("treated_mean","control_mean","difference","effective_controls",
        "largest_control_share","fixed_weight_se","difference_over_se"):
      number(c[k],row[k],k)


def check_log(lines, b, prefix, reference, gaps):
  # The original radius control weights are proportional to raw usage.
  tr,co,point,se,ratio = lines[LOG_ROWS[prefix]-1].split()
  assert int(tr) == b["matched_treated"]
  if int(co) != b["matched_controls"]:
    assert prefix=="p99_strata" and int(co)==b["selected_treated"]+b["selected_controls"]-int(tr)
    assert b["matched_controls"]==778 and int(co)==1233
    gaps.add((prefix,"controls"))
  contrast = b[reference["law"]]
  for k,printed in [("difference",point),("fixed_weight_se",se),("difference_over_se",ratio)]:
    value = contrast[k]
    if printed==".":
      assert value is None
      continue
    if not rounds(value,printed):
      gaps.add((prefix,k))
      print(f"{prefix} {k} {value:.10f}, log {printed}")
  if reference["law"] == "pair_frequency":
    d = float(reference["float_difference"])
    s = float(reference["float_se"])
    assert rounds(d,point) and rounds(s,se) and rounds(d/s,ratio), prefix


def main(source,log,result,output,ref):
  check_rows(source,output,ref,MODELS)
  lines = read_pinned(log,LOG)
  check_records(records(result),lines,ref)


def check_records(data,lines,ref):
  assert [r["result_type"] for r in data] == [
    "LoadResult","IsidResult","TableResult","SqlCreateResult",
    *(["BinaryLogitResult","EstimateStoreResult","PredictionResult"]*3),
    "EstimateTableResult",*(["PsMatchResult"]*17),"ExportResult"]
  snapshots = data[13]["data"]["models"]
  for i,(name,stored) in enumerate(zip(MODELS,snapshots,strict=True)):
    check_fit(name,data[4+i*3]["data"],stored,ref)
    assert data[5+i*3]["data"] == dict(name=stored["name"],estimator="logit",stored_count=i+1)
  groups = groupby(read_csv(ref/"contrasts.csv"),key=lambda row:row["prefix"])
  gaps = set()
  seen = set()
  for actual,(prefix,expected) in zip(data[14:-1],groups,strict=True):
    b = actual["data"]
    rows = list(expected)
    seen.add(prefix)
    check_method(b,rows[0],ref,prefix)
    check_units(b,ref,prefix)
    check_contrasts(b,rows)
    check_log(lines,b,prefix,rows[-1],gaps)
  assert seen == set(LOG_ROWS)
  assert gaps == {("p02_r4","fixed_weight_se"),("p02_r5","fixed_weight_se"),
    ("p02extra_r5","difference"),("p99_strata","controls")}, gaps
  print("Verified 17 matches, 26 contrasts, 45,475 unit records and two stratifications")
  print("73/77 numeric log cells agree directly, plus 8 blanks. Three rounding gaps and one count explained.")


if __name__ == "__main__":
  if len(sys.argv)!=6:
    raise SystemExit("usage: check_matching.py nswpsid.da1 mma25p2matching.txt result.jsonl matching_scores.csv reference")
  main(*map(Path,sys.argv[1:]))
