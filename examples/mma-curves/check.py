"""Compare the eight line artifacts with base R, source grids and SVG metadata."""
import argparse
import csv
from decimal import Decimal
import hashlib
import json
import math
from pathlib import Path
import re
import shutil
import statistics
import struct
import subprocess
import tempfile
import xml.etree.ElementTree as ET

ROOT = Path(__file__).resolve().parent
GRIDS = {
  "kernels": ("kernel", "z", 251, {
    "kernel_shapes": ["kuniform", "kepanechnikov", "kepanstata", "kgaussian"],
    "kernel_compact": ["ktriangular", "kquartic", "ktriweight", "ktricubic"],
    "kernel_fourth": ["k4thordergauss", "k4thorderquartic"],
  }),
  "mills": ("cutoff", "c", 100, {"figure_16_2": ["mills", "cdf", "density"]}),
  "weibull": ("weibull", "t", 800, {
    "figure_17_2a": ["density"], "figure_17_2b": ["survival"],
    "figure_17_2c": ["hazard"], "figure_17_2d": ["cumulative"],
  }),
}


def require(test, message):
  if not test:
    raise ValueError(message)


def read_csv(path):
  with path.open() as stream:
    return [{key: float(value) for key, value in row.items()} for row in csv.DictReader(stream)]


def check_svg(path, x, variables, rows):
  root = ET.parse(path).getroot()
  read = lambda key: float(root.attrib["data-"+key])
  require(not root.findall(".//{*}circle") and root.find("{*}title").text,
          f"{path.name} has unexpected circles or lacks a title")
  paths = root.findall(".//{*}path[@class='line-series']")
  require([p.get("data-variable") for p in paths] == variables, "wrong line roles")
  require(len(set(p.attrib["stroke"] for p in paths)) == len(paths), "line colors")
  indices = sorted(range(len(rows)), key=lambda i: rows[i][x])
  for series, y in zip(paths, variables, strict=True):
    require(list(map(int,series.attrib["data-row-indices"].split(","))) == indices,
            f"{y} source order")
    coords = re.findall(r"([ML])([^ ]+) ([^ML]+)",series.attrib["d"])
    xs = list(map(float,series.attrib["data-x-values"].split(",")))
    ys = list(map(float,series.attrib["data-y-values"].split(",")))
    for j, (i, vx, vy, (op, sx, sy)) in enumerate(zip(indices,xs,ys,coords,strict=True)):
      require(vx == rows[i][x] and vy == rows[i][y], f"{y} raw value {i}")
      px = read("plot-left")+read("plot-width")*(vx-read("x-min"))/(read("x-max")-read("x-min"))
      py = read("plot-top")+read("plot-height")*(read("y-max")-vy)/(read("y-max")-read("y-min"))
      require(op == ("M" if j == 0 else "L") and abs(px-float(sx)) < 1e-9 and
              abs(py-float(sy)) < 1e-9, f"{y} geometry at {i}")


def single(x):
  return struct.unpack("f", struct.pack("f", x))[0]


def source_kernel_row(x):
  # Stata's default generated variables were single precision, including z.
  z = single(x)
  inside, wide = int(abs(z)<1), int(abs(z)<math.sqrt(5))
  phi = math.exp(-z*z/2)/math.sqrt(2*math.pi)
  return list(map(single,[
    z, inside, inside/2, (1-abs(z))*inside, 0.75*(1-z*z)*inside, wide,
    0.75*(1-z*z/5)/math.sqrt(5)*wide, 15/16*(1-z*z)**2*inside,
    35/32*(1-z*z)**3*inside, 70/81*(1-abs(z)**3)**3*inside, phi,
    (3-z*z)*phi/2, 15/32*(3-10*z*z+7*z**4)*inside,
  ]))


def source_checks(source, rows, example):
  if example == "kernels":
    data = (source/"mma09p3kernels.asc").read_bytes()
    require(hashlib.sha256(data).hexdigest() ==
            "658b3d2a16d02df924f898b9eee0bdc3894eb68106909a20b0ee3551b796aa8a", "kernel input")
    values = [x for row in rows for x in source_kernel_row(row["z"])]
    for x, token in zip(values, data.split(), strict=True):
      # Source uses single precision and fixed-width decimal output.
      limit = Decimal('5e-7' if abs(x) >= 1 else '5e-8')
      require(abs(Decimal(x)-Decimal(token.decode())) <= limit, f"kernel output {x} vs {token}")
    require(all(r["kuniform"] == 0 for r in rows if abs(r["z"]) == 1), "strict boundary")
    for k in ("k4thordergauss","k4thorderquartic"):
      require(min(r[k] for r in rows)<0, "fourth-order negative lobe")
  elif example == "mills":
    data = (source/"mma16p2mills.txt").read_bytes()
    require(hashlib.sha256(data).hexdigest() ==
            "9047960abefc83a6a1846cd005c6b225ebda1e63b494bc68322234b3d4962687", "Mills log")
    for label, key in [("c","c"),("PHIc","cdf"),("phic","density"),("lamdac","mills")]:
      line = next(l for l in data.decode("latin1").splitlines() if l.strip().startswith(label+" |"))
      n,*printed = line.split("|")[1].split()
      values = [r[key] for r in rows]
      require(int(n)==len(rows), "Mills N")
      for op,token in zip([statistics.mean,statistics.stdev,min,max],printed,strict=True):
        require(abs(op(values)-float(token)) <= 6e-7, f"Mills summary {key}: {token}")


def replay(binary, source, work, name):
  grid, x, n, figures = GRIDS[name]
  shutil.copy(ROOT/f"{grid}_grid.csv",work)
  run = subprocess.run([binary,"--json","-f",ROOT/f"{name}.td"],cwd=work,
                       check=True,capture_output=True,text=True)
  results = [json.loads(s) for s in run.stdout.splitlines()]
  outputs = [r["data"] for r in results if r.get("result_type") == "LinePlotResult"]
  rows = read_csv(work/f"{grid}_curves.csv")
  ref = read_csv(work/f"{name}_ref.csv")
  require(len(rows)==n and list(rows[0])==list(ref[0]), f"{name} shape")
  for i, (actual, expected) in enumerate(zip(rows, ref, strict=True)):
    for key,value in expected.items():
      require(math.isclose(value,actual[key],rel_tol=1e-12,abs_tol=1e-13),
              f"{name} row {i} {key}: {actual[key]} vs {value}")
  for (stem, variables), report in zip(figures.items(),outputs,strict=True):
    require(report["candidate_rows"] == n and report["x_variable"] == x and
            report["path"] == stem+".svg" and
            [s["variable"] for s in report["lines"]] == variables and
            all(s["point_count"]==n and s["omitted_rows"]==0 for s in report["lines"]),
            "line metadata")
    check_svg(work/f"{stem}.svg", x, variables, rows)
  source_checks(source, rows, name)
  print(f"{name}: {n*len(rows[0])} R values, {len(figures)} SVGs, "
        f"{n*sum(map(len,figures.values()))} vertices")


if __name__=="__main__":
  parser=argparse.ArgumentParser(description=__doc__)
  parser.add_argument("binary",type=Path)
  parser.add_argument("source",type=Path)
  args=parser.parse_args()
  with tempfile.TemporaryDirectory() as tmp:
    work=Path(tmp)
    subprocess.run(["Rscript",ROOT/"reference.R"],cwd=work,check=True)
    for name in GRIDS:
      replay(args.binary.resolve(),args.source.resolve(),work,name)
