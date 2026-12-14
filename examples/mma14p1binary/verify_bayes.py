#!/usr/bin/env python3
"""Compare charter-fishing Bayesian predictions with independent R integration."""

import argparse
import csv
import hashlib
import json
import math
from pathlib import Path
import runpy
import subprocess

HERE = Path(__file__).resolve().parent
SOURCE = "1fb6f7d5abaf790d4df2c6a13a499ca42c0db4f950d941ba92565c30b4ab6c22"
check_svg = runpy.run_path(str(HERE.parent / "mma-curves/check.py"))["check_svg"]


def require(condition, message):
  if not condition:
    raise ValueError(message)


def read(path):
  with path.open(newline="") as f:
    return list(csv.DictReader(f))


def logit(p):
  return math.log(p) - math.log1p(-p)


def check_model(fit, reference):
  require(fit["command_name"] == "logit" and fit["predictors"] == ["lnrelp"], "design")
  require(fit["outcome"] == "charter" and fit["include_intercept"], "outcome or intercept")
  require(fit["observation_count"] == 630 and fit["sample"]["dropped_observations"] == 0, "sample")
  require(fit["sampler"] == "bernoulli_logit_slice" and fit["sigma_prior"] is None, "sampler")
  require((fit["chains"], fit["draws"], fit["burnin"], fit["seed"]) == (4,2000,500,1414), "run")
  size = fit["chains"] * fit["draws"]
  errors = []
  for est, d, ref in zip(fit["estimates"], fit["diagnostics"], reference, strict=True):
    require(est["name"] == ref["name"], "parameter order")
    require(.99 < d["r_hat"] < 1.01, "chain agreement")
    size = min(size, d["ess_bulk"], d["ess_tail"])
    require(size > 400, "effective sample size")
    errors.append(abs(est["mean"] - float(ref["mean"])) / d["mcse_mean"])
    errors.append(abs(est["sd"] - float(ref["sd"])) / d["mcse_sd"])
    for key in ("lower", "upper"):
      require(abs(est["ci_" + key] - float(ref[key])) <
              18 * float(ref["sd"]) / math.sqrt(d["ess_tail"]), "coefficient limits")
    print(est["name"], est, d)
  require(max(errors) <= 7, "parameter mean or SD error")
  print(f"Maximum discrepancy in parameter means and SDs {max(errors):.4f} MCSE")
  return size


def check_predictions(fit, data, reference, exact, work):
  size = check_model(fit, reference)
  a, b = reference
  covariance = float(a["covariance"])
  sd1, sd2 = float(a["sd"]), float(b["sd"])
  require(len(data) == len(exact) == 630, "prediction count")
  avg = sum(float(v["x"]) for v in exact) / len(exact)
  sx = math.sqrt(sum((float(v["x"]) - avg)**2 for v in exact) / len(exact))
  require(abs(avg - fit["predictor_centers"][0]) < 1e-12, "predictor centering")
  for prior, scale in zip(fit["priors"], [1.5, 1/sx], strict=True):
    require(not prior["supplied"] and prior["prior"]["mean"] == 0, "prior origin")
    require(abs(scale - prior["prior"]["sd"]) < 1e-12, "prior scale")
  means, endpoints, simulated = [], [], []
  for row, target in zip(data, exact, strict=True):
    x = row["lnrelp"]
    require(row["source_row"] == int(target["source_row"]), "original row order")
    require(row["charter"] == int(target["y"]) and abs(x - float(target["x"])) < 1e-13, "row design")
    sd = math.sqrt(sd1**2 + 2*x*covariance + x*x*sd2**2)
    p = float(target["probability"])
    means.append(abs(logit(row["probability"]) - logit(p)) * math.sqrt(size) / sd)
    for key in ("lower", "upper"):
      estimate = row["probability_" + key]
      endpoints.append(abs(logit(estimate) - logit(float(target[key]))) * math.sqrt(size) / sd)
    frequency = row["choice_rep"]
    simulated.append(abs(frequency - p) * math.sqrt(size/(p*(1-p))))
    require(abs(row["choice_rep_std"]**2 - frequency*(1-frequency)) < 1e-13, "Bernoulli SD")
    ones = round(frequency*8000)
    require(abs(frequency - ones/8000) < 1e-14, "binary simulation mean")
    for key, q in [("lower", .025), ("upper", .975)]:
      # Linear quantiles of an ordered vector with 8000 - ones zeros.
      endpoint = min(1,max(0,7999*q - (7999-ones)))
      require(abs(endpoint - row["choice_rep_" + key]) < 1e-10, "response limits")
  for label, values, bound in [
    ("probability means", means, 7), ("probability limits", endpoints, 18),
    ("simulated responses", simulated, 7),
  ]:
    require(all(math.isfinite(v) and v <= bound for v in values), label)
    print(f"{len(values)} {label}, maximum scaled error {max(values):.4f}")
  check_svg(work / "charter.svg", "lnrelp",
            ["probability", "probability_lower", "probability_upper", "classical"], data)
  print("Verified all four curves and 2520 plotted coordinates")


def main():
  args = argparse.ArgumentParser(description=__doc__)
  args.add_argument("cli",type=Path)
  args.add_argument("source",type=Path)
  args.add_argument("destination",type=Path)
  opts = args.parse_args()
  require(hashlib.sha256(opts.source.read_bytes()).hexdigest() == SOURCE, "unexpected Nldata.asc")
  work = opts.destination.resolve()
  work.mkdir(parents=True,exist_ok=False)
  source = subprocess.check_output(["awk","-f",HERE / "nldata_to_csv.awk",opts.source])
  (work / "Nldata.csv").write_bytes(source)
  subprocess.run(["Rscript",HERE / "bayes_reference.R","Nldata.csv","."], cwd=work,check=True)
  script = (HERE / "bayes.td").read_text() + "\nhead 630\n"
  (work / "check.td").write_text(script)
  binary = opts.cli.resolve()
  def run():
    return subprocess.check_output([binary,"--json","-f","check.td"],cwd=work)
  raw = run()
  (work / "output.jsonl").write_bytes(raw)
  (work / "charter.svg").rename(work / "first.svg")
  require(run() == raw, "seeded replay")
  require((work / "first.svg").read_bytes() == (work / "charter.svg").read_bytes(), "SVG replay")
  events = [json.loads(line) for line in raw.splitlines()]
  require(not any(e.get("error") for e in events), "unexpected command error")
  fit, = [e["data"] for e in events if e["result_type"] == "BayesMcmcResult"]
  t = events[-1]["data"]
  data = [dict(zip(t["columns"], row, strict=True)) for row in t["rows"]]
  check_predictions(fit, data, read(work / "posterior.csv"), read(work / "predictive.csv"), work)


if __name__ == "__main__":
  main()
