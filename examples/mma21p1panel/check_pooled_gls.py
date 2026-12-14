#!/usr/bin/env python3
"""Inspect the four Table 21.7 columns and the separate selection diagnostic."""
import csv
import json
import math
from pathlib import Path
import re
import sys

import check_gee_bootstrap_matrices as boot

COLUMNS = "model alpha beta robust_se bootstrap_se default_se robust_p n people replications".split()
NAMES = ["ind","exch","ar1","unstr"]
# Printed display on p. 725. The fourth bootstrap cell is empty.
PRINTED = [[7.442,.083,.029,.032,.009], [7.346,.120,.052,.060,.014],
           [7.440,.084,.037,.050,.012], [7.426,.091,.050,None,.014]]


def verify_attempts(report, ar1, path, text):
  assert report["estimator"]=="pooled_pivot_gee_resampling_diagnostic"
  assert report["bootstrap_inference"] is False
  assert not {"covariance_matrix","standard_error","confidence_level","interval_method"} & report.keys()
  assert report["replications"]==500 and report["observation_count"]==5320
  assert report["parameter_names"]==["_cons","lnwg"] and report["outcome"]=="lnhr"
  assert report["cluster_labels"]==list(map(str,range(1,533)))
  assert report["sample"]==dict(total_observations=5320,dropped_observations=0,weights=None,
    retained_indices=list(range(5320)),cluster_groups=[str(g) for g in range(1,533) for _ in range(10)])
  for field in ["seed","rng","cluster_count","cluster_order","cluster_index_base","replicate_cluster_indices"]:
    assert report[field]==ar1[field], field
  assert report["time_values"]==list(range(1979,1989))
  assert report["time_variable"]=="year" and report["entity_variable"]=="id"
  reference = boot.rows(path)
  attempts = [dict(status="converged",point=report["original"])]+report["attempts"]
  assert len(attempts)==501
  success = same = 0
  selected = [0]*10
  maximum = 0
  for i,(record,ref) in enumerate(zip(attempts,reference,strict=True)):
    assert int(ref["replicate"])==i
    if not ref["slope"]:
      assert i>0 and ref["iterations"]=="100" and not ref["periods"]
      assert set(record)=={"status","reason"} and record["status"]=="failed", i
      assert "did not converge before iteration limit" in record["reason"], i
      continue
    assert set(record)=={"status","point"} and record["status"]=="converged", i
    point = record["point"]
    periods = list(map(int,ref["periods"].split(":")))
    assert periods==point["score_time_values"] and point["score_observation_count"]==532*len(periods)
    assert point["iterations"]==int(ref["iterations"])
    assert len(point["coefficients"])==2
    for value,key in zip([*point["coefficients"],point["phi"],point["max_abs_scaled_score"]],
        ["intercept","slope","phi","guard"],strict=True):
      error = abs(value-float(ref[key]))
      assert error<1e-10, (i,key,error)
      maximum = max(maximum,error)
    if i:
      success += 1
      same += periods==report["original"]["score_time_values"]
      for t in periods:
        selected[t-1979] += 1
  assert report["successful"]==success==431 and report["failed"]==500-success==69
  assert report["same_score_periods"]==same==155
  assert report["period_selection_counts"]==selected
  assert "Attempts = 500, converged = 431, failed = 69, same score periods as original = 155" in text
  assert "Failed attempts = 69\t" in text and "No redraws, bootstrap SEs or intervals" in text
  for t,count in enumerate(selected,1979):
    original = "no" if t==1983 else "yes"
    assert f"{t}\t{original}\t{count}\n" in text
  return maximum


def audit(source, work):
  raw, log = boot.sources(source)
  directory = work/"json"
  for file in ["MOM.csv",boot.OUTPUT,boot.DRAWS,boot.MATRICES,"pooled_gls.csv"]:
    assert (directory/file).read_bytes()==(work/"text"/file).read_bytes(), file
  events = list(map(json.loads,(directory/"result").read_text().splitlines()))
  text = (work/"text/result").read_text()
  assert len(events)==69 and all(e["schema_version"]==1 and "error" not in e for e in events)
  # The first 50 records are the unchanged paired three-model workflow.
  boot.audit_point(events[:30],text.split("unstrbootse was not estimated")[0],directory,work/"points",raw,log)
  error = boot.audit_draws(events[:50],text,directory,work,log)
  assert events[54]["result_type"]=="PooledPivotStabilityResult"
  pivot = events[54]["data"]
  diagnostic = verify_attempts(pivot,events[33]["data"],work/"stability.csv",text)
  original = events[27]["data"]["models"]+events[28]["data"]["models"]
  for j,name in enumerate(["gee_working","gee_adjusted"]):
    report = events[55+j]["data"]
    assert report["coefficient_table"]["source"]==name and report["coefficient_table"]["row_count"]==8
    assert report["models"]==original[j::2]
  assert pivot["original"]["coefficients"]==[c["value"] for c in original[6]["coefficients"]]
  assert events[-2]["data"]["headers"]==COLUMNS
  screen = text.split("\t".join(COLUMNS)+"\n")
  assert len(screen)==2
  terminal = list(csv.reader(screen[1].split("(4 rows shown)")[0].splitlines(),delimiter="\t"))
  vectors = re.findall(r"(?m)^(\w+bootse)\[1,2\]\s+_bs_1\s+_bs_2\s+se\s+([\d.]+)",log)
  missing = set()
  for i,(name,row,displayed,tsv) in enumerate(zip(NAMES,boot.rows(directory/"pooled_gls.csv"),
      events[-2]["data"]["rows"],terminal,strict=True)):
    assert list(row)==COLUMNS
    work_fit, adjusted = original[2*i:2*i+2]
    a,b = work_fit["coefficients"]
    slope = adjusted["coefficients"][1]
    if i<3:
      assert vectors[i][0]==name+"bootse" and round(float(vectors[i][1]),3)==PRINTED[i][3]
    expected = [name,a["value"],b["value"],slope["standard_error"],
      events[47]["data"]["rows"][i][1] if i<3 else None,b["standard_error"],
      slope["p_value"],5320,532,500 if i<3 else None]
    assert expected==displayed
    for fields in [list(row.values()),tsv]:
      assert fields[0]==name
      for cell,reference in zip(fields[1:],expected[1:],strict=True):
        if reference is None:
          assert cell in ("","NA")
        else:
          assert math.isfinite(float(cell)) and float(cell)==reference
    for key,actual,printed in zip(COLUMNS[1:6],expected[1:6],PRINTED[i],strict=True):
      assert (actual is None)==(printed is None)
      if printed is not None and round(actual,3)!=printed:
        missing.add((name,key))
  assert missing=={("exch","alpha"),("ind","bootstrap_se"),("exch","bootstrap_se"),("ar1","bootstrap_se")}
  print(f"Eight reports, four columns, 1,500 paired fits (max error {error:.3g}) and 15/19 printed matches.")
  print(f"500 stability attempts with 69 failures. All score grids and iteration counts match. Max error {diagnostic:.3g}.")


if __name__=="__main__":
  if not __debug__ or len(sys.argv)!=3:
    raise SystemExit("usage: python3 check_pooled_gls.py author_dir work_dir (assertions required)")
  audit(*map(Path,sys.argv[1:]))
