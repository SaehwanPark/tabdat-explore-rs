"""Reproduce both Chapter 4 comparisons with a local binary and original sources."""
import argparse
import csv
import hashlib
import json
from contextlib import chdir
from pathlib import Path
import subprocess
import tempfile
import xml.etree.ElementTree as ET

from prepare import prepare, SOURCES

ROOT = Path(__file__).resolve().parent
TABLES = {
  "weighted": ("olsusual olsrobust wlsusual wlsrobust glsusual glsrobust".split(),
               "b7b659257ac73db40ba1173dbb686eaa58e3faff1d0ea94c900858373744c910"),
  "iv": (["olswrong", "iv", "twosls", "ivineff"],
         "bacf6644ae5ef9e86a5aee32f8753a317a7e1b00830df19f75b6c2712a8c5361"),
}


def require(ok, message):
  if not ok:
    raise ValueError(message)


def close(actual, expected, probability=False):
  expected = float(expected)
  tolerance = 1e-8 * abs(expected) if probability else 1e-10
  require(abs(actual-expected) <= tolerance, f"{actual} vs {expected}")


def check_fit(fit, ref):
  name = ref["name"]
  n = int(ref["n"])
  estimator = "ols"
  if name.startswith(("wls","gls")):
    estimator = name[:3]
  elif name in {"ivusual","iv","cube","ivineff"}:
    estimator = "2sls"
  robust = name.endswith("robust") or name in {"olswrong","iv","twosls","ivineff"}
  outcome = {"first":"x", "transformed":"y_div_x"}.get(name, "y")
  predictors = ["x"]
  if name in {"reduced","first"}:
    predictors = ["z"]
  if name in {"manual","twosls"}:
    predictors = ["xhat"]
  if name == "transformed":
    predictors = ["unit","one_div_x"]
  intercept = name != "transformed"
  terms = (["intercept"] if intercept else []) + predictors
  require(fit["estimator"] == estimator and fit["outcome"] == outcome and
          fit["covariance"] == ("robust" if robust else "nonrobust"), f"{name} method")
  require(fit["predictors"] == predictors and fit["include_intercept"] == intercept and
          [c["name"] for c in fit["coefficients"]] == terms and
          fit["covariance_parameter_names"] == terms, f"{name} parameter order")
  require(len(fit["covariance_matrix"]) == 2 and
          all(len(row) == 2 for row in fit["covariance_matrix"]), "wrong covariance shape")
  require(fit["observation_count"] == n and fit["df_residual"] == n-2, "N or residual df")
  require(fit["sample"]["total_observations"] == n and
          fit["sample"]["dropped_observations"] == 0, "wrong estimation cohort")
  require(len(fit["coefficients"]) == 2, "expected two coefficients")
  for i, coefficient in enumerate(fit["coefficients"], 1):
    for key, field in [("b","value"), ("se","standard_error"), ("t","statistic"), ("p","p_value")]:
      close(coefficient[field], ref[key+str(i)], key=="p")
    for j in (1,2):
      close(fit["covariance_matrix"][i-1][j-1], ref[f"v{min(i,j)}{max(i,j)}"])
  close(fit["r_squared"], ref["r2"])
  close(fit["root_mse"], ref["rmse"])


def printed_table(source, kind, models):
  path = (source / SOURCES[kind][0]).with_suffix(".txt")
  require(hashlib.sha256(path.read_bytes()).hexdigest() == TABLES[kind][1], "wrong author log")
  block = path.read_text(encoding="latin1").rsplit("Variable |", 1)[1].split("legend:")[0]
  rows = [line.split("|")[1].split() for line in block.splitlines() if "|" in line]
  if kind == "iv":
    # The manual second-stage slope has its own xhat row.
    for j in (2,3):
      rows[j].insert(2, rows[j+2][0])
    del rows[4:6]
  require(len(rows)==6 and all(len(row)==len(models) for row in rows), "author table shape")
  for m, cells in zip(models, zip(*rows), strict=True):
    values = [c[field] for c in m["coefficients"] for field in ("value","standard_error")]
    values += [m["observation_count"], m["r_squared"]]
    for value, cell in zip(values, cells, strict=True):
      require(abs(value-float(cell)) <= 0.0005, f"{m['name']} {value} vs printed {cell}")


def replay(binary, source, kind):
  cmd = [str(binary), "--json", "-f", str(ROOT / f"{kind}.td")]
  result = subprocess.run(cmd, check=True, stdout=subprocess.PIPE, text=True)
  rows = [json.loads(line) for line in result.stdout.splitlines()]
  require(all(r.get("error") is None for r in rows), "command failed")
  fits = [r["data"] for r in rows if r["result_type"] == "RegressionResult"]
  with open(f"{kind}_reference.csv") as stream:
    refs = list(csv.DictReader(stream))
  for fit, ref in zip(fits, refs, strict=True):
    check_fit(fit, ref)
  by_name = {r["name"]: r for r in refs}
  tables = [r["data"] for r in rows if r["result_type"] == "EstimateTableResult"]
  require(len(tables) == 1, "missing comparison")
  models = tables[0]["models"]
  require([m["name"] for m in models] == TABLES[kind][0], "incorrect comparison order")
  n = SOURCES[kind][2]
  for m in models:
    check_fit(m, by_name[m["name"]])
    require(m["sample"]["retained_indices"] == list(range(n)), "wrong row order")
    require(m["reference_distribution"] == "student_t" and
            m["inference_degrees_of_freedom"] == n-2, "wrong coefficient reference")
    if m["estimator"] != "ols":
      require(m["log_likelihood"] is None and m["log_likelihood_convention"] is None,
              "unexpected likelihood")
  if kind == "iv":
    ratio = next(r["data"]["rows"][0][0] for r in rows if r["result_type"]=="TableResult"
                 and r["data"]["headers"]==["iv_ratio"])
    close(ratio, by_name["iv"]["b2"])
    for m, instrument in [(models[1],"z"),(models[3],"zcube")]:
      require(m["linear_specification"] == {"kind":"2sls", "exogenous":[],
              "endogenous":["x"],"instruments":[instrument]}, "incorrect IV design")
  else:
    for m in models[2:]:
      variable = "precision" if m["estimator"]=="wls" else "variance_scale"
      require(m["linear_specification"] == {"kind": m["estimator"], "variable": variable},
              "wrong source for weights")
  printed_table(source, kind, models)
  with open(f"{kind}_predictions.csv") as stream:
    exported = list(csv.DictReader(stream))
  names = SOURCES[kind][1].split()
  original = (source / SOURCES[kind][0]).read_text().splitlines()
  for i, (line, row) in enumerate(zip(original, exported, strict=True)):
    require(int(row["id"]) == i+1, "wrong exported id")
    for name, token in zip(names, line.split(), strict=True):
      require(float(row[name]) == float(token), f"changed value at {i} {name}")
    x = float(row["x"])
    if kind == "weighted":
      for key, expected in (("precision",1/abs(x)), ("variance_scale",x*x),
                            ("y_div_x",float(row["y"])/x), ("one_div_x",1/x), ("unit",1)):
        close(float(row[key]), expected)
      for m in models[2:]:
        w = 1/abs(x) if m["estimator"] == "wls" else 1/(x*x)
        require(m["sample"]["weights"][i] == w, "wrong effective weight")
      means = [("gls_mean","glsrobust", x)]
    else:
      close(float(row["zcube"]),float(row["z"])**3)
      means = [("structural","iv",x), ("xhat","first",float(row["z"]))]
    for column, model, regressor in means:
      ref = by_name[model]
      close(float(row[column]), float(ref["b1"]) + float(ref["b2"])*regressor)
  print(f"{kind}: {len(fits)} R fits, {n} exported rows, {len(models)*6} printed cells")


def explore(binary):
  cmd = [str(binary), "--json", "-f", str(ROOT / "iv_explore.td")]
  output = subprocess.run(cmd, check=True, stdout=subprocess.PIPE, text=True)
  tables = [r["data"] for r in map(json.loads,output.stdout.splitlines())
            if r["result_type"] == "TableResult"]
  require(len(tables)==2 and tables[1]["headers"] ==
          ["row_var","column_var","n","covariance","correlation"], "missing IV matrix")
  with open("iv_pairs.csv") as stream:
    pairs = list(csv.DictReader(stream))
  with open("iv.csv") as stream:
    rows = list(csv.DictReader(stream))
  require(len(pairs) == 15 and len(list(Path.cwd().glob("iv_*.svg"))) == 10,
          "wrong number of pairs or figures")
  for (a,b,n,v,c), ref in zip(tables[1]["rows"], pairs, strict=True):
    require([a,b,n]==[ref["a"],ref["b"],len(rows)], "wrong pair or size")
    close(v,ref["covariance"])
    close(c,ref["correlation"])
    if a == b:
      continue
    svg = ET.parse(f"iv_{a}_{b}.svg").getroot()
    points = svg.findall(".//{*}circle[@class='scatter-point']")
    for i, (point,row) in enumerate(zip(points,rows,strict=True)):
      require(point.get("data-row-index") == str(i) and point.get("data-x-variable") == b
              and point.get("data-y-variable") == a and float(point.get("data-x")) == float(row[b])
              and float(point.get("data-y")) == float(point.get("data-display-y")) == float(row[a]),
              f"wrong point in {a} against {b} at row {i}")
  print("iv exploration: 15 covariances and correlations, 100000 scatter points")


def check_clusters(binary):
  # Auxiliary stress test. These arbitrary groups have no empirical interpretation.
  Path("cluster.td").write_text('''use weighted.csv
sql """SELECT *, 1/abs(x) AS precision, x*x AS v, CAST(ceil(id/5) AS BIGINT) AS g FROM active ORDER BY id""" into weights
regress y x, wls(precision) cluster(g)
estimates store a
regress y x, gls(v) cluster(g)
estimates store b
use iv.csv
sql """SELECT *, CAST(ceil(id/500) AS BIGINT) AS g FROM active ORDER BY id""" into design
ivregress 2sls y, endog(x) iv(z) cluster(g)
estimates store c
estimates table a b c
''')
  cmd = [str(binary), "--json", "-f", "cluster.td"]
  output = subprocess.run(cmd, check=True, stdout=subprocess.PIPE, text=True)
  comparison = json.loads(output.stdout.splitlines()[-1])["data"]
  with open("clusters.csv") as stream:
    refs = list(csv.DictReader(stream))
  for model, ref in zip(comparison["models"], refs, strict=True):
    n = 10000 if ref["name"] == "2sls" else 100
    require(model["estimator"] == ref["name"] and model["covariance"] == "cluster(g)"
            and model["cluster_count"] == 20 and model["cluster_variable"] == "g"
            and model["inference_degrees_of_freedom"] == 19
            and model["df_residual"] == n-2, "wrong clustered model or df")
    require(model["sample"]["retained_indices"] == list(range(n)) and
            model["sample"]["cluster_groups"] == [str(i//(n//20)+1) for i in range(n)],
            "wrong clustered sample")
    for i, coefficient in enumerate(model["coefficients"],1):
      close(coefficient["value"],ref[f"b{i}"])
      close(coefficient["p_value"],ref[f"p{i}"],True)
      for j in (1,2):
        close(model["covariance_matrix"][i-1][j-1], ref[f"v{min(i,j)}{max(i,j)}"])
  print("auxiliary CR1 checks: 3 clustered reports, 20 groups, t(19)")


if __name__ == "__main__":
  parser = argparse.ArgumentParser(description=__doc__)
  parser.add_argument("binary", type=Path)
  parser.add_argument("source", type=Path)
  args = parser.parse_args()
  binary, source = args.binary.resolve(), args.source.resolve()
  with tempfile.TemporaryDirectory() as work:
    with chdir(work):
      for kind in TABLES:
        prepare(source, kind)
      subprocess.run(["Rscript", ROOT/"reference.R", source], check=True)
      for kind in TABLES:
        replay(binary, source, kind)
      explore(binary)
      check_clusters(binary)
