"""Check the printed means, source correction, both fits and four SVGs."""
import csv
import hashlib
import json
import math
from pathlib import Path
import re
import subprocess
import sys
import tempfile
import xml.etree.ElementTree as ET

if not __debug__ or len(sys.argv) != 3:
  raise SystemExit("Usage: python3 check_earnings.py author-directory result-directory (without -O)")
source, work = map(lambda s: Path(s).resolve(), sys.argv[1:])
root = Path(__file__).resolve().parent
errors = []
curve_errors = []


def read(path):
  with path.open(encoding="utf-8", newline="") as stream:
    return list(csv.DictReader(stream))


def near(actual, expected, label):
  x, y = float(actual), float(expected)
  assert math.isfinite(x) and math.isfinite(y), (label,x,y)
  assert abs(x-y) <= 1e-10+1e-9*abs(y), (label,x,y)
  if label in ("score", "p_value") and 0 < y < 1e-8:
    assert abs(x/y-1) < 1e-7, (label,x,y)
  errors.append(abs(x-y)/max(1,abs(y)))
  if label == "trend":
    curve_errors.append(abs(x-y))


def check_means(ref):
  groups = read(work / "group_means.csv")
  controls = read(ref / "group_means.csv")
  assert len(groups) == len(controls) == 2
  log = (source / "mma25p1treatment.txt").read_text(encoding="latin1")
  for g, r in zip(groups, controls):
    assert list(g) == list(r)
    part = log.split("-> TREAT = "+g["treat"]+"\n",1)[1].split("-> TREAT",1)[0]
    for field, value in r.items():
      near(g[field],value,field)
      if field in ("treat","people","printed_u74","printed_u75"):
        continue
      term = "TREAT" if field == "assigned" else field.removeprefix("corrected_").upper()
      match = re.search(r"^\s*"+term+r"\s+\|\s+(\d+)\s+([\d.]+)", part, re.M)
      assert match and match[1] == g["people"], term
      digits = len(match[2].partition(".")[2])
      assert round(float(g[field]),digits) == float(match[2]), (field,g[field],match[2])
  # The digest is from p. 890. For each of the 12 variables in printed
  # order, then N, join treated and control cells with one space and LF.
  names = ("age educ nodegree black hisp marr printed_u74 printed_u75 "
           "re74 re75 re78 assigned people").split()
  table = ""
  for col in names:
    digits = 0 if col in ("re74","re75","re78","people") else 2
    table += " ".join(f"{float(g[col]):.{digits}f}" for g in groups)+"\n"
  assert hashlib.sha256(table.encode()).hexdigest() == (
    "06f726275d240ef54ba2fe2d9a2903a0b686e51ee2e68638acd491f8b55bfa01"), "Table 25.3 differs from the printed numbers"


def check_model(ref, name, fit, stored):
  assert fit["converged"] and fit["observation_count"] == 2675 and fit["event_count"] == 185
  assert fit["sample"]["retained_indices"] == list(range(2675))
  assert fit["reference_distribution"] == "asymptotic_standard_normal"
  assert stored["name"] == name
  for key in ("sample","covariance_matrix","predictors","log_likelihood"):
    assert stored[key] == fit[key]
  coef = read(ref / (name+"_fit.csv"))
  V = read(ref / (name+"_cov.csv"))
  assert len(coef) == len(V) == len(fit["coefficients"]) == len(stored["coefficients"]) == 14
  names = [row["term"] for row in coef]
  for i, row in enumerate(coef):
    term = {"(Intercept)":"intercept", "interaction":(
      "old_interaction" if name=="original" else "fixed_interaction")}.get(row["term"], row["term"])
    b = fit["coefficients"][i]
    assert term == b["name"] == stored["coefficients"][i]["name"]
    for key in list(row)[1:]:
      near(b[key],row[key],key)
    for key, value in stored["coefficients"][i].items():
      assert b[key] == value
    assert list(V[i]) == names and len(fit["covariance_matrix"][i]) == 14
    for actual, value in zip(fit["covariance_matrix"][i],V[i].values()):
      near(actual,value,"covariance")


def check_svg(path, rows):
  svg = ET.parse(path).getroot()
  assert int(svg.get("data-candidate-rows")) == len(rows) and float(svg.get("data-jitter-y")) == 0
  left, top, width, height = (float(svg.get("data-plot-"+s)) for s in ("left","top","width","height"))
  xmin,xmax,ymin,ymax = (float(svg.get("data-"+s)) for s in ("x-min","x-max","y-min","y-max"))

  def project(index, y, cx, cy):
    x = float(rows[index]["score"])
    assert xmin <= x <= xmax and ymin <= y <= ymax
    assert abs(float(cx)-(left+width*(x-xmin)/(xmax-xmin))) < 1e-8
    assert abs(float(cy)-(top+height*(ymax-y)/(ymax-ymin))) < 1e-8

  marks = [node for node in svg.iter() if node.get("class") == "scatter-point"]
  visible = [i for i,r in enumerate(rows) if float(r["re78"]) < 20000]
  assert [int(node.get("data-row-index")) for node in marks] == visible
  for i,node in zip(visible,marks):
    y = float(rows[i]["re78"])
    assert float(node.get("data-x")) == float(rows[i]["score"])
    assert float(node.get("data-y")) == float(node.get("data-display-y")) == y
    project(i,y,node.get("cx"),node.get("cy"))
  curve, = [node for node in svg.iter() if node.get("class") == "line-series"]
  assert curve.get("data-variable") == "trend"
  order = sorted(range(len(rows)),key=lambda i:float(rows[i]["score"]))
  assert list(map(int,curve.get("data-row-indices").split(","))) == order
  for axis,column in (("x","score"),("y","trend")):
    raw = list(map(float,curve.get("data-"+axis+"-values").split(",")))
    assert raw == [float(rows[i][column]) for i in order]
  points = curve.get("d").removeprefix("M").split("L")
  assert len(points) == len(rows)
  for i,point in zip(order,points):
    project(i,float(rows[i]["trend"]),*point.split())
  return len(marks)


def audit(ref):
  for file, sha in [
      ("nswpsid.da1","810f6dbfbe0ffbcc52676946c330f49d4d8bf5cafc06980e912ca945ac7f4e44"),
      ("mma25p1treatment.do","8476ebd50aa5f889fef502036216c9a2ab897bf64efe28cdd93d4fcbff9394e2"),
      ("mma25p1treatment.txt","f06c09769fd8812061955d67dca78665fbdae68592186efd41003723f9985bdd")]:
    assert hashlib.sha256((source/file).read_bytes()).hexdigest() == sha, file
  raw = source / "nswpsid.da1"
  subprocess.run(["Rscript", str(root / "earnings_reference.R"), str(raw), str(ref)],check=True)
  rows = read(work / "nswpsid.csv")
  support = read(work / "support.csv")
  fields = "treat age educ black hisp marr re74 re75 re78 u74_source u75_source".split()
  tokens = [s.split() for s in raw.read_text().splitlines() if s.strip()]
  assert len(rows) == len(support) == len(tokens) == 2675
  for i, (row,s,values) in enumerate(zip(rows,support,tokens),1):
    assert row["source_row"] == s["source_row"] == str(i)
    assert [row[key] for key in fields] == values
    for key in ("treat","re78","u74_source","u75_source"):
      assert float(row[key]) == float(s[key])
    for yr,other in [("74","75"),("75","74")]:
      assert int(s["u"+yr]) == (float(row["re"+yr]) == 0) == int(row["u"+other+"_source"])
  # Page 893 reports the group limits to four places. Author output
  # prints the revised limits with rounded score output.
  for group, printed, revised in [
      ("1",(0.0005,0.9420),(0.0006526,0.9748755)),
      ("0",(0.0000,0.9371),(4.49e-11,0.9735255))]:
    for model,limits in [("original",printed),("corrected",revised)]:
      p = [float(s[model+"_score"]) for s in support if s["treat"] == group]
      for val, expected in zip((min(p), max(p)),limits):
        if model == "original":
          assert round(val,4) == expected
        else:
          assert abs(val-expected) <= (5e-14 if expected < 1e-10 else 1e-7)
  check_means(ref)
  results = [json.loads(s) for s in (work/"results.jsonl").read_text().splitlines()]
  assert len(results) == 51 and all(e["schema_version"] == 1 and "error" not in e for e in results)
  assert results[17]["data"]["rows"] == [[1,185,177,179,0,2],[0,2490,1067,1146,28,107]]
  marks = 0
  for j,(model,prefix) in enumerate([("original","old"),("corrected","new")]):
    check_model(ref,model,results[8+3*j]["data"],results[14]["data"]["models"][j])
    scores = read(ref / (model+"_scores.csv"))
    assert len(scores) == 2675
    for row, expected in zip(support,scores):
      assert row["source_row"] == expected["source_row"]
      near(row[model+"_score"],expected["score"],"score")
      near(row[prefix+"_min"],expected["lower"],"min")
      near(row[prefix+"_max"],expected["upper"],"max")
      assert row[model+"_overlap"].upper() == expected["in_overlap"]
    for g in ("comparison","treated"):
      stem = model+"_"+g
      chart = read(work / (stem+".csv"))
      reference = read(ref / (stem+".csv"))
      assert len(chart) == len(reference)
      for r,v in zip(chart, reference):
        assert r["source_row"] == v["source_row"]
        assert float(r["re78"]) == float(v["re78"])
        assert r["visible"] == (r["re78"] if float(v["re78"]) < 20000 else "")
        near(r["score"],v["score"],"score")
        near(r["trend"],v["trend"],"trend")
      marks += check_svg(work / (stem+".svg"),chart)
  assert len(curve_errors) == 2569 and marks == 2052
  print(f"26 printed cells, 24 corrected log means, {len(errors)} numerical checks, "
        f"{marks} marks, {len(curve_errors)} line vertices, largest scaled error {max(errors):.3g}, "
        f"largest absolute trend error {max(curve_errors):.3g}")


with tempfile.TemporaryDirectory() as temp:
  audit(Path(temp))
