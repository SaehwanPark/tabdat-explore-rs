#!/usr/bin/env python3
"""Audit Chapter 12 midpoint and Monte Carlo normal integration independently."""

import argparse
import csv
from decimal import Decimal
import hashlib
import math
from pathlib import Path
import re
import subprocess
import sys


HERE = Path(__file__).resolve().parent
N_VALUES = (10, 25, 50, 100, 500, 1000, 1000, 100000, 1000000)
SEED = 10101
MIDPOINT_FIELDS = ("points", "lower", "upper", "mean_x", "mean_exp_neg_exp_x")
MC_FIELDS = (
  "run", "draws", "seed", "mean_x", "mean_exp_neg_exp_x", "mcse_x",
  "mcse_exp_neg_exp_x", "covariance",
)
AUTHOR_SHA256 = {
  "mma12p1integration.do": "bb557ec2515edc8a73682cf0859cb85a847aa996a19a48c6c26b5dd5c45e0772",
  "mma12p1integration.txt": "f2470a521e2a95018afbc80d3b8127978a57e1adab6febf31b3a5588bf1befa1",
}

sys.path.insert(0, str(HERE.parent / "mma26p1melogit"))
from verify_measurement_error import Xoshiro256PlusPlus


REFERENCE_R = r'''
args <- commandArgs(TRUE)
stopifnot(length(args) == 2, file.exists(args[1]), !file.exists(args[2]))
dir.create(args[2])
u <- read.csv(args[1], stringsAsFactors=FALSE)$uniform
stopifnot(length(u) == 1000000, all(u > 0 & u < 1), all(is.finite(u)))
sizes <- c(10, 25, 50, 100, 500, 1000, 1000, 100000, 1000000)
midpoint <- do.call(rbind, lapply(c(20, 200, 2000), function(points) {
  x <- -5 + (seq_len(points) - .5) * 10 / points
  data.frame(points=points, lower=-5, upper=5,
    mean_x=sum(x*dnorm(x))*10/points,
    mean_exp_neg_exp_x=sum(exp(-exp(x))*dnorm(x))*10/points)
}))
mc <- do.call(rbind, lapply(seq_along(sizes), function(run) {
  x <- qnorm(u[seq_len(sizes[run])])
  f <- exp(-exp(x))
  data.frame(run=run, draws=sizes[run], seed=10101, mean_x=mean(x),
    mean_exp_neg_exp_x=mean(f), mcse_x=sd(x)/sqrt(sizes[run]),
    mcse_exp_neg_exp_x=sd(f)/sqrt(sizes[run]), covariance=cov(x, f))
}))
integrand <- function(x) exp(-exp(x))*dnorm(x)
truth <- data.frame(mean_x=integrate(function(x) x*dnorm(x), -Inf, Inf)$value,
  mean_exp_neg_exp_x=integrate(integrand, -Inf, Inf, rel.tol=1e-11)$value,
  truncated_mean_exp_neg_exp_x=integrate(integrand, -5, 5, rel.tol=1e-11)$value)
write.csv(midpoint, file.path(args[2], 'midpoint.csv'), row.names=FALSE, quote=FALSE)
write.csv(mc, file.path(args[2], 'monte_carlo.csv'), row.names=FALSE, quote=FALSE)
write.csv(truth, file.path(args[2], 'truth.csv'), row.names=FALSE, quote=FALSE)
'''


def rows(path):
  with path.open(newline="") as stream:
    return list(csv.DictReader(stream))


def near(actual, expected, label, tolerance=3e-9):
  actual, expected = float(actual), float(expected)
  if not math.isfinite(actual) or not math.isfinite(expected) or abs(actual - expected) > tolerance * (1 + abs(expected)):
    raise ValueError(f"{label}: {actual!r} != {expected!r}")


def write_uniforms(path):
  rng = Xoshiro256PlusPlus(SEED)
  with path.open("w", newline="") as stream:
    writer = csv.writer(stream, lineterminator="\n")
    writer.writerow(("draw", "uniform"))
    for draw in range(1, 1000001):
      writer.writerow((draw, format(rng.open_uniform(), ".17g")))


def run_native(binary, directory):
  return subprocess.run([str(binary), str(directory)], capture_output=True, text=True)


def source_audit(author, midpoint_reference, mc_reference):
  for name, digest in AUTHOR_SHA256.items():
    path = author / name
    if not path.is_file() or hashlib.sha256(path.read_bytes()).hexdigest() != digest:
      raise ValueError(f"{name}: author SHA-256 mismatch")
  program = (author / "mma12p1integration.do").read_text(errors="replace")
  log = (author / "mma12p1integration.txt").read_text(errors="replace")
  if "midpointrule 20 -5 5" not in program or "midpointrule 200 -5 5" not in program or "midpointrule 2000 -5 5" not in program:
    raise ValueError("author midpoint checkpoints changed")
  calls = [int(value) for value in re.findall(r"simintegration\s+(\d+)", program)]
  if calls != list(N_VALUES):
    raise ValueError("author Monte Carlo checkpoints changed")
  midpoint = []
  pattern = re.compile(
    r"Evaluation points:\s*(\d+).*?"
    r"Midpoint rule estimate of E\[x\] is:\s*([^\s]+).*?"
    r"Midpoint rule estimate of E\[exp\(-exp\(x\)\)\] is:\s*([^\s]+)", re.S,
  )
  for points, mean_x, mean_f in pattern.findall(log):
    midpoint.append((int(points), float(mean_x), float(mean_f)))
  if [row[0] for row in midpoint] != [20, 200, 2000]:
    raise ValueError("author midpoint log is incomplete")
  rounding_differences = []
  for actual, expected in zip(midpoint, midpoint_reference, strict=True):
    for field, shown, value in zip(("mean_x", "mean_exp_neg_exp_x"), actual[1:],
                                   (expected["mean_x"], expected["mean_exp_neg_exp_x"]), strict=True):
      exponent = Decimal(str(shown)).as_tuple().exponent
      if abs(shown - float(value)) > 0.5 * 10.0 ** exponent + 1e-12:
        raise ValueError(f"author midpoint {actual[0]} {field} does not round to independent result")
      if shown != float(value):
        rounding_differences.append(("midpoint", actual[0], field, shown - float(value)))
  mc = []
  pattern = re.compile(
    r"Number of simulations:\s*(\d+).*?"
    r"Monte Carlo estimate of E\[x\] is:\s*([^\s]+).*?"
    r"Monte Carlo estimate of E\[exp\(-exp\(x\)\)\] is:\s*([^\s]+)", re.S,
  )
  for draws, mean_x, mean_f in pattern.findall(log):
    mc.append((int(draws), float(mean_x), float(mean_f)))
  if [row[0] for row in mc] != list(N_VALUES):
    raise ValueError("author Monte Carlo log is incomplete")
  for actual, expected in zip(mc, mc_reference, strict=True):
    if actual[0] != int(float(expected["draws"])):
      raise ValueError("author Monte Carlo draw order changed")
    if not all(math.isfinite(value) for value in actual[1:]):
      raise ValueError("author Monte Carlo log contains a nonfinite estimate")
  return rounding_differences, mc


def compare_outputs(native, reference):
  midpoint = rows(native / "midpoint.csv")
  midpoint_reference = rows(reference / "midpoint.csv")
  if list(midpoint[0]) != list(MIDPOINT_FIELDS) or len(midpoint) != 3:
    raise ValueError("native midpoint schema or size changed")
  if list(midpoint_reference[0]) != list(MIDPOINT_FIELDS):
    raise ValueError("R midpoint schema changed")
  for actual, expected in zip(midpoint, midpoint_reference, strict=True):
    if int(actual["points"]) != int(expected["points"]) or int(actual["points"]) not in (20, 200, 2000):
      raise ValueError("midpoint checkpoint order changed")
    for field in MIDPOINT_FIELDS[1:]:
      near(actual[field], expected[field], f"midpoint {actual['points']} {field}", 2e-12)
  mc = rows(native / "monte_carlo.csv")
  mc_reference = rows(reference / "monte_carlo.csv")
  if list(mc[0]) != list(MC_FIELDS) or len(mc) != len(N_VALUES):
    raise ValueError("native Monte Carlo schema or size changed")
  if list(mc_reference[0]) != list(MC_FIELDS):
    raise ValueError("R Monte Carlo schema changed")
  for index, (actual, expected) in enumerate(zip(mc, mc_reference, strict=True)):
    if int(float(actual["run"])) != index + 1 or int(float(actual["draws"])) != N_VALUES[index] or int(float(actual["seed"])) != SEED:
      raise ValueError(f"Monte Carlo checkpoint {index + 1} metadata changed")
    for field in MC_FIELDS[3:]:
      near(actual[field], expected[field], f"Monte Carlo {actual['draws']} {field}", 2e-12)
  for field in MC_FIELDS[1:]:
    if mc[5][field] != mc[6][field]:
      raise ValueError(f"duplicate 1000-draw checkpoint differs in {field}")
  truth = rows(reference / "truth.csv")[0]
  near(truth["mean_x"], 0.0, "full-line E[x]", 1e-10)
  near(truth["mean_exp_neg_exp_x"], 0.38175646475548342, "full-line E[exp(-exp(x))]", 2e-12)
  near(midpoint[-1]["mean_exp_neg_exp_x"], truth["truncated_mean_exp_neg_exp_x"],
       "2,000-point truncated quadrature error", 8e-12)
  return midpoint_reference, mc_reference


def audit_controls(binary, root):
  occupied = root / "occupied"
  occupied.mkdir()
  sentinel = occupied / "midpoint.csv"
  sentinel.write_text("preserve this midpoint\n")
  result = run_native(binary, occupied)
  if result.returncode == 0 or "already exists" not in result.stderr + result.stdout:
    raise ValueError("occupied output directory was overwritten")
  if sentinel.read_text() != "preserve this midpoint\n" or list(occupied.iterdir()) != [sentinel]:
    raise ValueError("occupied output artifacts changed")
  first, second = root / "replay_1", root / "replay_2"
  for directory in (first, second):
    result = run_native(binary, directory)
    if result.returncode:
      raise RuntimeError(result.stderr.strip() or result.stdout.strip() or "native replay failed")
  for name in ("midpoint.csv", "monte_carlo.csv"):
    if (first / name).read_bytes() != (second / name).read_bytes():
      raise ValueError(f"replay changed {name}")


def main():
  parser = argparse.ArgumentParser(description=__doc__)
  parser.add_argument("binary", type=Path)
  parser.add_argument("author_directory", type=Path)
  parser.add_argument("fresh_output_directory", type=Path)
  args = parser.parse_args()
  binary, author, output = args.binary.resolve(), args.author_directory.resolve(), args.fresh_output_directory.resolve()
  if output.exists():
    raise ValueError(f"fresh output directory already exists: {output}")
  output.mkdir()
  uniforms = output / "independent_uniforms.csv"
  write_uniforms(uniforms)
  reference_script = output / "reference.R"
  reference_script.write_text(REFERENCE_R)
  reference = output / "reference"
  subprocess.run(["Rscript", str(reference_script), str(uniforms), str(reference)], check=True)
  native = output / "native"
  result = run_native(binary, native)
  if result.returncode:
    raise RuntimeError(result.stderr.strip() or result.stdout.strip() or "native integration failed")
  midpoint_reference, mc_reference = compare_outputs(native, reference)
  rounding_differences, author_mc = source_audit(author, midpoint_reference, mc_reference)
  audit_controls(binary, output)
  print(f"PASS: 3 midpoint checkpoints, {len(mc_reference)} Monte Carlo checkpoints, sample covariance/MCSE, "
        f"full-line R quadrature, duplicate 1000 checkpoint and byte-identical replay")
  print(f"Author midpoint/log summaries pass pinned rounding audit; {len(rounding_differences)} midpoint values differ only by display rounding; "
        f"historical MC rows use a separate Stata stream ({len(author_mc)} rows)")


if __name__ == "__main__":
  main()
