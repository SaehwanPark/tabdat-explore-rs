#!/usr/bin/env python3
"""Verify the simulated design, two published summaries and Figure 16.1."""
import csv
from decimal import Decimal
import hashlib
import json
import math
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile
import xml.etree.ElementTree as ET

HERE = Path(__file__).resolve().parent
HASHES = {
  "asc":"8ec7ba9cf3da6854217f873441e47fd5492e777904057c8d9ca8f8ee00244ba6",
  "do":"8ebd642a8834d8a45ee48f1d6d432aa3ac22a9319aedf1df0e9776fb0959fbc4",
  "txt":"8b76e56738fb3f43e752749b6ba9dcc4b98ab55cd3a8d93d3e2facf75fadb638",
}
VARS = "e lnwage ystar ytrunc ycens dy xb sigma capphixb phixb lamda eytrunc eycens".split()
LINES = ["eytrunc","eycens","xb"]
MEANS = "mma16_conditional_means.csv"
PLOT = "figure_16_1.svg"
INSPECT = """run figure.td
use mma16_uniforms
sql SELECT draw_index,u,tabdat_gauss_quantile(u) AS z FROM active ORDER BY draw_index into normal_draws
export uniforms.csv
"""


def rows(path):
  with path.open(newline="") as f:
    return list(csv.DictReader(f))


def author(folder):
  paths = {key:folder/("mma16p1tobit."+key) for key in HASHES}
  for key,path in paths.items():
    assert hashlib.sha256(path.read_bytes()).hexdigest()==HASHES[key],path
  return paths["asc"],paths["txt"].read_text()


def printed(actual,token):
  if token==".":
    return actual==""
  if actual=="":
    return False
  expected = Decimal(token)
  return abs(expected-Decimal(str(actual)))<=Decimal(5).scaleb(expected.as_tuple().exponent-1)


def close(value,expected,tolerance):
  assert math.isclose(float(value),float(expected),abs_tol=tolerance,rel_tol=0),(value,expected)


def check_data(work,reference,source,log,summary):
  draws = rows(work/"uniforms.csv")
  assert len(draws)==400
  err = 0
  for i,(d,r) in enumerate(zip(draws,rows(reference/"uniforms.csv"),strict=True),1):
    assert int(d["draw_index"])==int(r["draw_index"])==i and float(d["u"])==float(r["u"])
    close(d["z"],r["z"],5e-13)
    err = max(err,abs(float(d["z"])-float(r["z"])))
  data = rows(work/MEANS)
  assert len(data)==200 and list(data[0])==["source_row",*VARS]
  for i,(d,r,line) in enumerate(zip(data,rows(reference/"means.csv"),source.read_text().splitlines(),strict=True),1):
    assert int(d["source_row"])==int(r["source_row"])==i
    for name in VARS:
      if d[name]=="" or r[name]=="":
        assert name=="ytrunc" and d[name]==r[name]=="" and d["dy"]=="0"
      else:
        assert float(d[name])==float(r[name]),(i,name,d[name],r[name])
    for name,token in zip(VARS[:6],line.split(),strict=True):
      assert printed(d[name],token),(i,name,d[name],token)
  assert sum(row["ytrunc"]=="" for row in data)==70
  # The first summary covers six fields, the second thirteen.
  assert [s["variable"] for s in summary]==VARS
  for s,r in zip(summary,rows(reference/"summaries.csv"),strict=True):
    assert s["variable"]==r["variable"] and s["count"]==int(r["n"])
    for a,b in (("mean","mean"),("std_dev","sd"),("minimum","minimum"),("maximum","maximum")):
      close(s[a],r[b],5e-11)
  for block,n in zip(log.split(". summarize\n")[1:3],(6,13),strict=True):
    entries = re.findall(r"(?m)^\s*(\w+)\s*\|\s*(\d+)\s+([-.\d]+)\s+([-.\d]+)\s+([-.\d]+)\s+([-.\d]+)",block.split("\n. ",1)[0])
    assert len(entries)==n
    for s,(name,count,*values) in zip(summary[:n],entries,strict=True):
      assert name==s["variable"] and int(count)==s["count"]
      for key,value in zip(("mean","std_dev","minimum","maximum"),values,strict=True):
        assert printed(s[key],value),(name,key,s[key],value)
  return data,err


def check_plot(path,data,artifact):
  assert artifact==dict(candidate_rows=200,width=900,height=660,path=PLOT,format="svg",x_variable="lnwage",
    coordinate_precision="float64",jitter_convention="deterministic_row_index_pattern_outcome_units",jitter_y=0,
    scatter=dict(variable="ystar",omitted_rows=0,point_count=200),
    lines=[dict(variable=name,omitted_rows=0,point_count=200) for name in LINES])
  root = ET.parse(path).getroot()
  ns = "{http://www.w3.org/2000/svg}"
  assert root.tag==ns+"svg" and root.get("role")=="img"
  assert root.findtext(ns+"title")=="Censoring and truncation at zero"
  labels = [node.text for node in root.iter(ns+"text")]
  for label in ("Log wage","Latent outcome","Truncated mean","Censored mean","Uncensored mean"):
    assert label in labels
  xs = [float(r["lnwage"]) for r in data]
  ys = [float(r[key]) for r in data for key in ["ystar",*LINES]]
  def limits(values):
    pad = .05*(max(values)-min(values))
    return min(values)-pad,max(values)+pad
  lo,hi = limits(xs)
  bottom,top = limits(ys)
  def position(i,key,x,y,px,py):
    assert float(x)==xs[i] and float(y)==float(data[i][key])
    close(px,90+730*(xs[i]-lo)/(hi-lo),1e-8)
    close(py,75+400*(top-float(y))/(top-bottom),1e-8)
  points = [e for e in root.iter(ns+"circle") if e.get("class")=="scatter-point"]
  assert len(points)==200
  for i,a in enumerate(points):
    assert a.get("data-x-variable")=="lnwage" and a.get("data-y-variable")=="ystar"
    assert int(a.get("data-row-index"))==i and a.get("data-display-y")==a.get("data-y")
    position(i,"ystar",a.get("data-x"),a.get("data-y"),a.get("cx"),a.get("cy"))
  order = sorted(range(200),key=xs.__getitem__)
  curves = [e for e in root.iter(ns+"path") if e.get("class")=="line-series"]
  for curve,key in zip(curves,LINES,strict=True):
    assert curve.get("data-variable")==key
    assert list(map(int,curve.get("data-row-indices").split(",")))==order
    x,y = [curve.get("data-"+axis+"-values").split(",") for axis in ("x","y")]
    tokens = re.findall(r"([ML])([^ML\s]+)\s+([^ML\s]+)",curve.get("d"))
    assert "".join(m+px+" "+py for m,px,py in tokens)==curve.get("d")
    for j,(i,v,w,(m,px,py)) in enumerate(zip(order,x,y,tokens,strict=True)):
      assert m==("L" if j else "M")
      position(i,key,v,w,px,py)


def main(binary,folder,reference):
  source,log = author(folder)
  with tempfile.TemporaryDirectory() as temp:
    base = Path(temp)
    for mode in ("text","json"):
      work = base/mode
      work.mkdir()
      for file in ("figure.td","simulation.td","mma16_seed.csv"):
        shutil.copyfile(HERE/file,work/file)
      (work/"inspect.td").write_text(INSPECT)
      result = subprocess.check_output([binary,"--"+mode,"-f","inspect.td"],text=True,cwd=work)
      assert (work/"mma16_seed.csv").read_bytes()==(HERE/"mma16_seed.csv").read_bytes()
      if mode=="text":
        assert f"SVG scatter saved to {PLOT}" in result
        for name in LINES:
          assert f"Overlaid line {name}: finite vertices = 200" in result
        continue
      events = list(map(json.loads,result.splitlines()))
      assert len(events)==19 and all(e["schema_version"]==1 and "error" not in e for e in events)
      assert [events[i]["data"]["rows"] for i in (1,3,6)]==[[[10101]],[[400]],[[200]]]
      assert events[8]["result_type"]=="SummarizeResult"
      assert events[14]["result_type"]=="PlotArtifactResult"
      for file in (MEANS,PLOT,"uniforms.csv"):
        assert (work/file).read_bytes()==(base/"text"/file).read_bytes()
      data,err = check_data(work,reference,source,log,events[8]["data"]["rows"])
      check_plot(work/PLOT,data,events[14]["data"])
  print(f"400 ordered uniforms. Maximum absolute qnorm error {err:.3g}. All 2,600 cells agree with R.")
  print("Matched all 1,200 source fields and both printed summaries (30 + 65).")
  print("Verified all 200 points, 600 line vertices and identical text and JSON artifacts.")


if __name__=="__main__":
  if len(sys.argv)!=4:
    raise SystemExit("usage: check_figure.py binary author_folder reference_folder")
  main(*(Path(p).resolve() for p in sys.argv[1:]))
