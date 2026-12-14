#!/usr/bin/env python3
"""Check native Gaussian fits against independent one-dimensional quadrature."""

import argparse
import csv
import json
import math
from pathlib import Path
import shutil
import subprocess

HERE = Path(__file__).resolve().parent


def require(condition, reason):
  if not condition:
    raise ValueError(reason)


def read(path):
  with path.open(newline="") as source:
    return list(csv.DictReader(source))


def compare(index, fit, report, rows, directory):
  x = f"x{index}"
  require(fit["predictors"] == [x] and fit["outcome"] == f"y{index}", "wrong model")
  require(fit["sample"] == {"total_observations": 1000, "dropped_observations": 0}, "sample")
  require(fit["observation_count"] == len(rows) == 1000, "row count")
  require(fit["sampler"] == "gaussian_block_gibbs", "sampler")
  require(fit["seed"] == 10101 * index and fit["thin"] == 1, "seed or thinning")
  require((fit["chains"], fit["draws"], fit["burnin"]) == (4, 2000, 500), "chain counts")
  for p, name in zip(fit["priors"], ["Intercept", x], strict=True):
    require(p["name"] == name and p["supplied"], "prior name")
    require(p["prior"] == {"family": "normal", "mean": 0, "sd": math.sqrt(10)}, "prior")
  require(report["headers"] == ["Variable", "Metric", "Value"], "diagnostic headers")
  require(report["rows"][-1] == ["sampler", "divergence_count", None], "Gibbs diagnostics")
  targets = read(directory / f"response{index}.csv")
  mean_errors, sd_errors, limits = [], [], []
  ess = fit["chains"] * fit["draws"]

  def endpoints(a, b, target, size):
    # Near-normal marginals on these 1000 rows. Around the 2.5% tails
    # the asymptotic normal quantile SE is 2.67 SD / sqrt(ESS).
    scale = math.sqrt(size) / float(target["sd"])
    limits.extend([abs(a - float(target["lower"])) * scale,
                   abs(b - float(target["upper"])) * scale])

  for j, (name, b, d, t) in enumerate(zip(
    ["Intercept", x, "sigma"], fit["estimates"], fit["diagnostics"], targets[:3], strict=True,
  )):
    require(b["name"] == name and b["mcse"] == d["mcse_mean"], "estimate order")
    for k, key in enumerate(("ess_bulk", "ess_tail", "r_hat", "mcse_mean", "mcse_sd")):
      require(report["rows"][j * 5 + k] == [name, key, d[key]], "diagnostic order")
    require(0.99 < d["r_hat"] < 1.01, "chain agreement")
    ess = min(ess, d["ess_bulk"], d["ess_tail"])
    require(ess > 400, "effective sample size")
    mean_errors.append(abs(b["mean"] - float(t["mean"])) / d["mcse_mean"])
    sd_errors.append(abs(b["sd"] - float(t["sd"])) / d["mcse_sd"])
    endpoints(b["ci_lower"], b["ci_upper"], t, d["ess_tail"])

  reference = read(directory / f"pred{index}.csv")
  start = 5 + 4 * (index - 1)
  mean_residuals, sd_residuals = [], []
  for i, (row, target) in enumerate(zip(rows, reference, strict=True)):
    require(row[0] == i + 1, "row order")
    mean, lo, hi, sd = row[start:start + 4]
    require(lo < mean < hi and sd > 0, "prediction interval or SD")
    scale = math.sqrt(ess) / float(target["sd"])
    mean_residuals.append(abs(mean - float(target["mean"])) * scale)
    sd_residuals.append(abs(sd - float(target["sd"])) * scale)
    if i == 0:
      endpoints(lo, hi, targets[3], ess)
  for values, limit, label in [
    (mean_errors, 6, "parameter mean / MCSE"), (sd_errors, 7, "parameter SD / MCSE"),
    (limits, 18, "equal-tail limits"), (mean_residuals, 8, "predictive mean"),
    (sd_residuals, 8, "predictive SD"),
  ]:
    require(all(math.isfinite(v) and v <= limit for v in values), label)
    print(f"Equation {index}, {label}, n={len(values)}, max scaled error {max(values):.4f}")


def main():
  args = argparse.ArgumentParser(description=__doc__)
  args.add_argument("cli", type=Path)
  args.add_argument("observations", type=Path)
  args.add_argument("destination", type=Path)
  opts = args.parse_args()
  work = opts.destination.resolve()
  work.mkdir(parents=True, exist_ok=False)
  shutil.copyfile(opts.observations, work / "observations.csv")
  subprocess.run(["Rscript", HERE / "separate_reference.R", "observations.csv", "."],
                 cwd=work, check=True)
  script = (HERE / "separate.td").read_text()
  (work / "fit.td").write_text(script + "\nhead 1000\n")

  def run():
    return subprocess.check_output([opts.cli.resolve(), "--json", "-f", "fit.td"], cwd=work)

  raw = run()
  (work / "result.jsonl").write_bytes(raw)
  require(raw == run(), "seeded replay")
  events = [json.loads(line) for line in raw.splitlines()]
  require(len(events) == 10 and not any(e.get("error") for e in events), "command sequence")
  rows = events[-1]["data"]["rows"]
  require(rows[0] == events[7]["data"]["rows"][0], "preview")
  require(all(r["count"] == 1000 for r in events[8]["data"]["rows"]), "summary sample")
  for i, offset in enumerate((1, 4), 1):
    compare(i, events[offset]["data"], events[offset + 1]["data"], rows, work)


if __name__ == "__main__":
  main()
