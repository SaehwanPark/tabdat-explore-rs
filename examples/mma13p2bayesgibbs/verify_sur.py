#!/usr/bin/env python3
"""Independently replay and audit the Chapter 13 two-equation SUR Gibbs chain."""

import argparse
import csv
from decimal import Decimal
import hashlib
import math
from pathlib import Path
import re
import statistics
import subprocess
import sys


HERE = Path(__file__).resolve().parent
PARAMETERS = (
  "beta1_intercept", "beta1_slope", "beta2_intercept", "beta2_slope",
  "sigma11", "sigma12", "sigma22",
)
OBS_FIELDS = ("row", "x1", "x2", "y1", "y2")
INNOVATION_FIELDS = ("sweep", "z1", "z2", "z3", "z4", "chi1", "w", "chi2")
DRAW_FIELDS = ("draw", *PARAMETERS)
SUMMARY_FIELDS = ("segment", "parameter", "count", "mean", "sd", "mean_over_sd")
ACF_FIELDS = ("parameter", "lag", "value")
N, BURN, RETAINED, TAU, SEED = 1000, 5000, 50000, 10, 10101
MASK = (1 << 64) - 1
AUTHOR_SHA256 = {
  "mma13p2bayesgibbs.sas": "c381202f48a4f5f0381c4e31e5eae45381ac7e7853b60131a0d5e702d616c4c0",
  "mma13p2bayesgibbs.lst": "317682303c8503ee711ced8aa8ebd2dee36cf419d23045ee35b998031af15096",
  "mma13p2bayesgibbs.log": "d944301bb21bea5b96ef4df3938492acb7f6d9644402917fc5db176a19708f3b",
}

sys.path.insert(0, str(HERE.parent / "mma26p1melogit"))
from verify_measurement_error import Xoshiro256PlusPlus


def rows(path):
  with path.open(newline="") as stream:
    return list(csv.DictReader(stream))


def close(actual, expected, label, tolerance=2e-11):
  actual, expected = float(actual), float(expected)
  if not math.isfinite(actual) or not math.isfinite(expected) or abs(actual - expected) > tolerance * (1 + abs(expected)):
    raise ValueError(f"{label}: {actual!r} != {expected!r}")


class GaussianVariates:
  """Exact open52/Box--Muller/Marsaglia--Tsang stream used by native stats."""

  def __init__(self, seed):
    self.rng = Xoshiro256PlusPlus(seed & MASK)
    self.spare = None

  def uniform(self):
    return self.rng.open_uniform()

  def normal(self):
    if self.spare is not None:
      result, self.spare = self.spare, None
      return result
    radius = math.sqrt(-2.0 * math.log(self.uniform()))
    angle = 2.0 * math.pi * self.uniform()
    self.spare = radius * math.sin(angle)
    return radius * math.cos(angle)

  def chi_square(self, degrees):
    d = 0.5 * degrees - 1.0 / 3.0
    c = 1.0 / math.sqrt(9.0 * d)
    for _ in range(100):
      z = self.normal()
      root = 1.0 + c * z
      if root <= 0:
        continue
      value = root * root * root
      uniform = self.uniform()
      z2 = z * z
      if uniform < 1.0 - 0.0331 * z2 * z2 or math.log(uniform) < z2 / 2.0 + d * (1.0 - value + math.log(value)):
        return 2.0 * d * value
    raise ValueError(f"Marsaglia--Tsang failed for chi-square df={degrees}")


def write_observations(path, n=N):
  normal = statistics.NormalDist()
  x1_stream = GaussianVariates(SEED)
  x2_stream = GaussianVariates(SEED + 10000)
  error_stream = GaussianVariates(SEED + 20000)
  with path.open("w", newline="") as stream:
    writer = csv.writer(stream, lineterminator="\n")
    writer.writerow(OBS_FIELDS)
    expected = []
    for row in range(1, n + 1):
      x1, x2 = normal.inv_cdf(x1_stream.uniform()), normal.inv_cdf(x2_stream.uniform())
      z1, z2 = normal.inv_cdf(error_stream.uniform()), normal.inv_cdf(error_stream.uniform())
      y1, y2 = 1.0 + x1 + z1, 1.0 + x2 - 0.5 * z1 + math.sqrt(0.75) * z2
      values = (row, x1, x2, y1, y2)
      writer.writerow((row, *(format(value, ".17g") for value in values[1:])))
      expected.append(values)
  return expected


def write_innovations(path, n=N, retained=RETAINED, *, burn=BURN, seed=SEED):
  sweeps = burn + retained
  beta, chi1, offdiag, chi2 = (GaussianVariates(seed + offset) for offset in (30000, 40000, 50000, 60000))
  with path.open("w", newline="") as stream:
    writer = csv.writer(stream, lineterminator="\n")
    writer.writerow(INNOVATION_FIELDS)
    for sweep in range(1, sweeps + 1):
      values = (sweep, beta.normal(), beta.normal(), beta.normal(), beta.normal(),
                chi1.chi_square(n + 5), offdiag.normal(), chi2.chi_square(n + 4))
      writer.writerow((sweep, *(format(value, ".17g") for value in values[1:])))


def write_run(path, n=N, retained=RETAINED, tau=TAU, *, burn=BURN, seed=SEED):
  with path.open("w", newline="") as stream:
    writer = csv.writer(stream, lineterminator="\n")
    writer.writerow(("observations", "burn", "retained", "tau", "seed", "prior_df"))
    writer.writerow((n, burn, retained, tau, seed, 5))


def check_observations(native, expected, n=N):
  actual = rows(native / "observations.csv")
  if not actual or list(actual[0]) != list(OBS_FIELDS) or len(actual) != n:
    raise ValueError("observations.csv schema or count changed")
  for index, (row, expected_row) in enumerate(zip(actual, expected, strict=True), 1):
    if int(float(row["row"])) != index:
      raise ValueError("observation row order changed")
    for field, value in zip(OBS_FIELDS[1:], expected_row[1:], strict=True):
      close(row[field], value, f"observation {index} {field}", 2e-10)


def check_run(native, n=N, retained=RETAINED, tau=TAU):
  actual = rows(native / "run.csv")
  fields = ("observations", "burn", "retained", "tau", "seed", "prior_df")
  if len(actual) != 1 or tuple(actual[0]) != fields:
    raise ValueError("native run.csv schema changed")
  expected = (n, BURN, retained, tau, SEED, 5)
  if tuple(float(actual[0][field]) for field in fields) != expected:
    raise ValueError("native run.csv configuration changed")


def check_draws(native, reference, retained=RETAINED):
  actual, expected = rows(native / "draws.csv"), rows(reference / "draws.csv")
  if list(actual[0]) != list(DRAW_FIELDS) or list(expected[0]) != list(DRAW_FIELDS) or len(actual) != retained or len(expected) != retained:
    raise ValueError("draws.csv schema, count, or keys changed")
  for index, (row, ref) in enumerate(zip(actual, expected, strict=True), 1):
    if int(float(row["draw"])) != index or int(float(ref["draw"])) != index:
      raise ValueError("posterior draw order changed")
    for parameter in PARAMETERS:
      close(row[parameter], ref[parameter], f"draw {index} {parameter}")
    sigma11, sigma12, sigma22 = (float(row[field]) for field in ("sigma11", "sigma12", "sigma22"))
    if sigma11 <= 0 or sigma22 <= 0 or sigma11 * sigma22 - sigma12 * sigma12 <= 0:
      raise ValueError(f"draw {index} covariance is not SPD")


def moments(values):
  values = list(values)
  mean = math.fsum(values) / len(values)
  sd = math.sqrt(math.fsum((value - mean) ** 2 for value in values) / (len(values) - 1))
  return mean, sd, mean / sd


def check_summary(native, reference, draws, retained=RETAINED):
  actual, expected = rows(native / "summary.csv"), rows(reference / "summary.csv")
  if list(actual[0]) != list(SUMMARY_FIELDS) or list(expected[0]) != list(SUMMARY_FIELDS) or len(actual) != 14:
    raise ValueError("summary.csv schema or count changed")
  if [row["segment"] for row in actual] != ["all"] * 7 + ["last_half"] * 7:
    raise ValueError("summary segment order changed")
  for row, ref in zip(actual, expected, strict=True):
    if row["segment"] != ref["segment"] or row["parameter"] != ref["parameter"] or int(float(row["count"])) != int(float(ref["count"])):
      raise ValueError("summary keys or counts changed")
    for field in ("mean", "sd", "mean_over_sd"):
      close(row[field], ref[field], f"summary {row['segment']} {row['parameter']} {field}")
  columns = {name: [float(row[name]) for row in draws] for name in PARAMETERS}
  half = retained // 2
  if all(all(draws[index][name] == draws[index + half][name] for name in PARAMETERS) for index in range(half)):
    raise ValueError("last-half posterior segment duplicates the full segment")
  for segment, values in (("all", columns), ("last_half", {name: value[retained // 2:] for name, value in columns.items()})):
    for parameter in PARAMETERS:
      mean, sd, ratio = moments(values[parameter])
      row = next(row for row in actual if row["segment"] == segment and row["parameter"] == parameter)
      if int(float(row["count"])) != len(values[parameter]):
        raise ValueError(f"summary count changed for {segment} {parameter}")
      for field, value in (("mean", mean), ("sd", sd), ("mean_over_sd", ratio)):
        close(row[field], value, f"native summary {segment} {parameter} {field}")


def autocorrelation(values, lag):
  mean = math.fsum(values) / len(values)
  centered = [value - mean for value in values]
  denominator = math.fsum(value * value for value in centered)
  return 1.0 if lag == 0 else math.fsum(a * b for a, b in zip(centered[:-lag], centered[lag:], strict=True)) / denominator


def check_acf(native, reference, draws):
  actual, expected = rows(native / "autocorrelation.csv"), rows(reference / "autocorrelation.csv")
  if list(actual[0]) != list(ACF_FIELDS) or list(expected[0]) != list(ACF_FIELDS) or len(actual) != 140:
    raise ValueError("autocorrelation.csv schema or count changed")
  for row, ref in zip(actual, expected, strict=True):
    if row["parameter"] != ref["parameter"] or int(float(row["lag"])) != int(float(ref["lag"])):
      raise ValueError("autocorrelation key/order changed")
    close(row["value"], ref["value"], f"acf {row['parameter']} lag {row['lag']}")
  columns = {name: [float(row[name]) for row in draws] for name in PARAMETERS}
  for row in actual:
    expected_value = autocorrelation(columns[row["parameter"]], int(float(row["lag"])))
    close(row["value"], expected_value, f"native acf {row['parameter']} lag {row['lag']}")


def historical_summary(author):
  for name, digest in AUTHOR_SHA256.items():
    path = author / name
    if not path.is_file() or hashlib.sha256(path.read_bytes()).hexdigest() != digest:
      raise ValueError(f"{name}: author SHA-256 mismatch")
  names = ("beta1_intercept", "beta1_slope", "beta2_intercept", "beta2_slope", "sigma11", "sigma12", "sigma22")
  aliases = ("d1 CONSTANT", "d1 R1", "d2 CONSTANT", "d2 R2", "SIGMA11", "SIGMA12", "SIGMA22")
  log = (author / "mma13p2bayesgibbs.lst").read_text(errors="replace")
  result = []
  for alias, name in zip(aliases, names, strict=True):
    match = re.search(rf"^\s*{re.escape(alias)}\s+([-+.\deE]+)\s+([-+.\deE]+)\s+([-+.\deE]+)", log, re.M)
    if not match:
      raise ValueError(f"historical summary missing {alias}")
    result.append((name, *(float(value) for value in match.groups())))
  if len(result) != 7:
    raise ValueError("historical posterior summary is incomplete")
  return result


def controls(binary, root):
  occupied = root / "occupied"
  occupied.mkdir()
  sentinel = occupied / "draws.csv"
  sentinel.write_text("preserve\n")
  result = subprocess.run([str(binary), str(occupied)], capture_output=True, text=True)
  if result.returncode == 0 or "already exists" not in result.stdout + result.stderr or sentinel.read_text() != "preserve\n":
    raise ValueError("occupied output was not preserved")
  invalid = root / "invalid_tau"
  result = subprocess.run([str(binary), str(invalid), "20", "5", "20", "0", str(SEED)], capture_output=True, text=True)
  if result.returncode == 0 or not any(word in result.stdout + result.stderr for word in ("tau", "positive", "invalid")):
    raise ValueError("tau=0 did not fail before output")
  if invalid.exists() and any(invalid.iterdir()):
    raise ValueError("invalid tau created output files")
  first, second = root / "replay_1", root / "replay_2"
  for directory in (first, second):
    result = subprocess.run([str(binary), str(directory), "20", "5", "20", "10", str(SEED)], capture_output=True, text=True)
    if result.returncode:
      raise RuntimeError(result.stderr.strip() or result.stdout.strip() or "small replay failed")
  for name in ("observations.csv", "draws.csv", "summary.csv", "autocorrelation.csv"):
    if (first / name).read_bytes() != (second / name).read_bytes():
      raise ValueError(f"small replay changed {name}")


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
  observations = output / "independent_observations.csv"
  expected_observations = write_observations(observations)
  innovations = output / "innovations.csv"
  write_innovations(innovations)
  run = output / "run.csv"
  write_run(run)
  native = output / "native"
  result = subprocess.run([str(binary), str(native)], capture_output=True, text=True)
  if result.returncode:
    raise RuntimeError(result.stderr.strip() or result.stdout.strip() or "native SUR failed")
  check_observations(native, expected_observations)
  check_run(native)
  reference = output / "reference"
  subprocess.run(["Rscript", str(HERE / "reference.R"), str(observations), str(innovations), str(run), str(reference)], check=True)
  check_draws(native, reference)
  native_draws = rows(native / "draws.csv")
  check_summary(native, reference, native_draws)
  check_acf(native, reference, native_draws)
  history = historical_summary(author)
  controls(binary, output)
  print(f"PASS: {RETAINED} complete native/R posterior draws, 14 summaries, 140 ACF values, "
        f"independent seeded DGP and innovations, SPD covariance checks, and replay/no-clobber controls")
  print("Historical SAS posterior summary")
  for name, mean, sd, statistic in history:
    print(f"  {name}: mean={mean:g}, sd={sd:g}, mean/sd={statistic:g}")


if __name__ == "__main__":
  main()
