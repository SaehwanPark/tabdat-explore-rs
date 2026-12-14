#!/usr/bin/env python3
"""MMA 21.2. Verify the compact display against independent R fits and dated logs."""
import csv
import hashlib
import json
import math
from pathlib import Path
import sys

import check_bootstrap_matrices as boot

MANUAL = "4de5e4335efb939deacf30a52b533b0959b371e1e78b9d33e64652fce56f126d"
MODELS = ["pols", "bextreg", "within", "fd", "gls", "ml"]
COLUMNS = "model alpha beta robust_se bootstrap_se default_se r2 rmse rss tss sigma_u sigma_e theta fit_n".split()
EXTRA = "residual_df robust_df robust_vce replications people_per_draw".split()
# Printed precision on p. 710. A blank is structurally inapplicable.
PRINTED = [
  [7.442, .083, .030, .030, .009, .015, .283, 427.225, 433.831, .000, .283, .000, 5320],
  [7.483, .067, .024, .019, .020, .021, .177, .363, 17.015, None, None, None, 532],
  [7.220, .168, .085, .084, .019, .016, .233, 259.398, 263.677, .181, .232, 1., 5320],
  [.001, .109, .084, .083, .021, .008, .296, 417.944, 420.223, None, None, None, 4788],
  [7.346, .119, .051, .056, .014, .014, .233, 288.860, 293.023, .161, .233, .585, 5320],
  [7.346, .120, .052, .058, .014, .014, .233, 288.612, 292.773, .162, .233, .586, 5320],
]


def compare(value, expected, key):
  if expected == "":
    assert value in ("", "NA", None), (key, value)
    return 0
  if key in ("fit_n", "residual_df", "robust_df"):
    assert str(value) == expected, (key, value, expected)
  error = abs(float(value)-float(expected))
  assert math.isfinite(error) and error < 1e-10, (key, value, expected)
  return error


def digest(path):
  with path.open("rb") as stream:
    return hashlib.file_digest(stream, "sha256").hexdigest()


def verify(source, work):
  raw = source/"MOM.dat"
  log = source/"mma21p1panfeandre.txt"
  manual = source/"mma21p2panmanual.txt"
  assert (digest(raw), digest(log), digest(manual)) == (boot.SOURCE, boot.LOG, MANUAL)
  native, text, ref = work/"json", work/"text", work/"ref"
  files = {p.name for p in native.glob("*.csv")}
  assert len(files)==14 and files == {p.name for p in text.glob("*.csv")}
  for name in files:
    assert digest(native/name) == digest(text/name), name
  events = [json.loads(line) for line in (native/"result").read_text().splitlines()]
  assert all(e["schema_version"]==1 and "error" not in e for e in events)
  reports = [e["data"] for e in events if "coefficient_table" in e["data"]]
  for result, name in zip(reports, ["model_terms","sandwich_terms"], strict=True):
    meta = result["coefficient_table"]
    assert meta["source"]==name and meta["row_count"]==12 and len(meta["columns"])==23
    assert len(result["models"])==6
  tables = [e["data"] for e in events if e["result_type"]=="TableResult"]
  display = (text/"result").read_text()
  actual = boot.rows(native/"hours_panel.csv")
  assert tables[-1]["headers"] == COLUMNS and len(actual)==6
  lines = display.split("\t".join(COLUMNS)+"\n")
  assert len(lines)==2
  terminal = list(csv.reader(lines[1].split("(6 rows shown)",1)[0].splitlines(),delimiter="\t"))
  paired = boot.rows(ref/"paired.csv")
  saved = boot.historical(log.read_text(), paired[:6], boot.between_single(raw))
  expected = boot.check_refits(boot.rows(native/"panel_bootstrap_refits.csv"),paired)
  assert tables[-2]["headers"]==["matched"] and tables[-2]["rows"]==[[6]]
  boot.check_outputs([e for e in events if e["result_type"]=="TableResult"][:-2],
    display, boot.rows(native/"panel_bootstrap_matrices.csv"), expected)
  first, second = log.read_text().splitlines(), manual.read_text().splitlines()
  slopes = [first[325], second[353], second[629], first[605], second[726], second[823]]
  gaps = set()
  maximum = 0
  for i, (name, row, full, out, screen, printed) in enumerate(zip(
      MODELS, actual, boot.rows(ref/"full.csv"), tables[-1]["rows"], terminal, PRINTED, strict=True)):
    assert list(row)==COLUMNS+EXTRA and row["model"]==name==full["model"]==out[0]==screen[0]
    assert len(out)==len(screen)==len(COLUMNS)
    assert row["replications"]=="500" and row["people_per_draw"]=="532"
    assert row["robust_vce"]==("hc1_between_unit_means" if i==1 else "cluster(id)")
    m, r = (report["models"][i] for report in reports)
    assert m["name"]==name and r["name"]==("behc1" if i==1 else name+"_cr")
    assert m["observation_count"]==r["observation_count"]==(4788 if i==3 else 5320)
    assert m["coefficients"][1]["name"]==("dlnwg" if i==3 else "lnwg")
    assert r["coefficients"][1]["name"]==["lnwg","lnwg","wx","dlnwg","gx","mx_star"][i]
    assert r["covariance"]==row["robust_vce"]
    assert r["cluster_count"]==(None if i==1 else 532)
    for key, cell in [("alpha",m["coefficients"][0]["value"]),("beta",m["coefficients"][1]["value"]),
        ("beta",r["coefficients"][1]["value"]),("default_se",m["coefficients"][1]["standard_error"]),
        ("robust_se",r["coefficients"][1]["standard_error"])]:
      compare(cell,row[key],key)
    full["bootstrap_se"] = expected[boot.NAMES[i]][0]
    for key in ("residual_df","robust_df"):
      compare(row[key],full[key],key)
    for j, (key, literal) in enumerate(zip(COLUMNS[1:], printed, strict=True),1):
      for value in [row[key],out[j],screen[j]]:
        maximum = max(maximum,compare(value,full[key],key))
      assert (literal is None)==(full[key]=="")
      if literal is not None and round(float(row[key]),3)!=literal:
        gaps.add((name,key))
    assert round(float(row["robust_se"]),7)==float(slopes[i].split("|")[1].split()[1])
    assert round(saved[boot.NAMES[i]][0],3)==printed[3]
  assert gaps=={("pols","robust_se"),("bextreg","rss"),("within","sigma_e"),("fd","r2"),("ml","alpha"),
    *((name,"bootstrap_se") for name in ("bextreg","within","gls","ml"))}, gaps
  assert first[893].split()[-2]=="16.652" and first[894].split()[-2]=="0.363"
  assert round(float(actual[1]["tss"])-float(actual[1]["rss"]),3)==PRINTED[1][7]
  assert first[931].split()[:3]==["r2","|","0.005"]
  for method, audit in [("fe",boot.check_fe), ("gls",boot.check_gls), ("ml",boot.check_ml)]:
    audit(native,ref/method,raw)
  print(f"72 numeric and 6 empty cells in CSV, text and JSON. Max absolute error {maximum:.3g}.")
  print("3,000 paired refits. 63 printed numeric matches. Five full-sample and four resampling differences.")


if __name__=="__main__":
  if not __debug__ or len(sys.argv)!=3:
    raise SystemExit("usage: python3 check_compact.py source_dir work_dir (assertions required)")
  verify(*map(Path,sys.argv[1:]))
