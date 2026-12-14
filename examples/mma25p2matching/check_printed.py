#!/usr/bin/env python3
"""Compare the book's matched counts, point estimates, percentages and SE labels."""
from itertools import groupby
from pathlib import Path
import re
import sys

from audit import LOG, check_rows, near, read_csv, read_pinned, records, rounds
from check_matching import (LOG_ROWS, MODELS, check_contrasts, check_method,
  check_records, check_units)

# MMA p. 895, in the order of the rows. Only radius has an analytical SE label.
# Each tuple gives matched group sizes, dollars, displayed SE and percent of $1794.
PRINTED = {
  "p02extra_nearest": (185,53,2385,1209,133),
  "p02extra_r3": (54,517,-7815,1118,-436),
  "p02extra_r4": (24,92,-9333,2282,-520),
  "p02extra_r5": (15,19,-2200,2986,-123),
  "p02_range": (185,1086,1452,1041,81),
  "p02extra_kernel": (185,1058,1309,975,73),
  "p99_nearest": (185,57,560,1098,31),
  "p99_r3": (57,583,-9358,997,-522),
  "p99_r4": (27,76,-7847,2066,-437),
  "p99_r5": (16,13,223,4551,12),
  "p99_range": (185,1146,2156,814,120),
  "p99_kernel": (185,1146,1518,890,85),
}


def check_grid(b,variant,ref,out,final):
  ref = ref/variant
  model = variant[:3]
  rows = read_csv(ref/"rows.csv")
  if variant.endswith("_range"):
    actual = read_csv(out/("dw"+variant[1:]+".csv"))
    assert list(actual[0]) == ["source_row","treat","re78",model]
    for a,e in zip(actual,rows,strict=True):
      assert (a["source_row"],a["treat"]) == (e["source_row"],e["treat"])
      assert float(a["re78"]) == float(e["re78"])
      near(float(a[model]),e[model],(model,a["source_row"]),atol=0)
  contrast, = read_csv(ref/"contrast.csv")
  prefix = model+"_strata"
  check_method(b,contrast,ref,prefix,initial=5,final=final)
  check_units(b,ref,prefix,size=len(rows))
  check_contrasts(b,[contrast])
  print(f"{variant} {len(rows)} ordered people, {final} blocks, {b['equal_treated']['difference']:.6f}")


def compare_printed(matches,logs,ref):
  boot = [s.split("|")[1].split() for s in logs
    if re.match(r"\s*att(nd|s|k|r)\s+\|",s) and s.endswith("(N)")]
  logged = dict(zip(LOG_ROWS,boot,strict=True))
  point_gaps, analytical_gaps = set(),set()
  print("Design/method       Treated Controls   Difference   % trial   Book SE   Comparator   Source")
  for key,(tr,co,dollars,se,pct) in PRINTED.items():
    b = matches[key]
    assert (b["matched_treated"],b["matched_controls"]) == (tr,co)
    radius = b["method"]["kind"]=="radius"
    result = b["pair_frequency" if radius else "equal_treated"]
    delta = result["difference"]
    if not rounds(delta,str(dollars)):
      point_gaps.add(key)
      assert int(delta)==dollars
    percent = 100*delta/1794
    assert rounds(percent,str(pct)), (key,percent,pct)
    if radius:
      label = "fixed weights"
      value = result["fixed_weight_se"]
      if not rounds(value,str(se)):
        analytical_gaps.add(key)
        if key.startswith("p99"):
          assert int(value)==se
        else:
          assert key=="p02extra_r4" and rounds(value,"2285.624")
    else:
      # Contrast the historical bootstrap columns, never use a fixed-weight
      # diagnostic or native resampling draw as a substitute for either one.
      source = key.replace("_range","_strata")
      label = "log bootstrap" if key==source else "log bootstrap (different grid)"
      n,observed,_,spread,*_ = logged[source]
      assert int(n)==200
      native = matches[source]["equal_treated"]["difference"]
      if source=="p99_nearest":
        probe, = read_csv(ref/"binary32.csv")
        assert not rounds(native,observed) and rounds(probe["nearest"],observed)
      else:
        assert rounds(native,observed)
      value = float(spread)
      assert not rounds(value,str(se))
    print(f"{key:19s} {tr:7d} {co:8d} {delta:12.3f} {percent:9.3f} {se:9d} {value:12.3f}   {label}")
  assert point_gaps=={"p99_kernel"}
  assert analytical_gaps=={"p02extra_r4","p99_r3","p99_r4","p99_r5"}
  print("Matched all 24 counts and 12 percentages. Nearest-dollar agreement for 11/12 "
    "estimates and 2/6 radius diagnostics. No bootstrap inference.")


def main(source,log,result,output,ref):
  data = records(result)
  check_rows(source,output,ref,MODELS)
  logs = read_pinned(log,LOG)
  check_records(data[:32],logs,ref)
  assert [r["result_type"] for r in data[32:]] == ["PsMatchResult","SqlCreateResult",
    "SqlCreateResult","PsMatchResult","ExportResult","ActivateResult","SqlCreateResult",
    "PsMatchResult","ExportResult"]
  keys = [key for key,_ in groupby(read_csv(ref/"contrasts.csv"),key=lambda r:r["prefix"])]
  matches = dict(zip(keys,[r["data"] for r in data[14:31]],strict=True))
  for variant,i,final in (("p99_full",32,8),("p02_range",35,6),("p99_range",39,7)):
    b = data[i]["data"]
    if variant.endswith("_range"):
      assert data[i+1]["data"]["path"] == "dw"+variant[1:]+".csv"
    check_grid(b,variant,ref,output.parent,final)
    matches[variant] = b
  compare_printed(matches,logs,ref)


if __name__=="__main__":
  if len(sys.argv)!=6:
    raise SystemExit("expected nswpsid.da1 mma25p2matching.txt result.jsonl matching_scores.csv reference")
  main(*map(Path,sys.argv[1:]))
