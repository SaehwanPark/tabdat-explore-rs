#!/usr/bin/env python3
"""Independently audit the Chapter 7 probit pairs bootstrap."""

import argparse
import csv
import hashlib
import math
from pathlib import Path
import re
import subprocess


HERE = Path(__file__).resolve().parent
SEED, OBS = 10105, 40
AUTHOR_SHA256 = {
  "mma07p4boot.asc": "12fce22eb22241653fdb3dff7b407451213fa8e75b260ac346b8b5b5fba708a2",
  "mma07p4boot.do": "3f7f2078284188f6e2056212902f84e3331a573f6e9ff8228b1cadc98a807d61",
  "mma07p4boot.txt": "17a423bac3d3f6d2032a54525e126becee8fe7418571d0358868e492619f6a60",
}
SOURCE_FIELDS = ("source_row", "y", "x")
BASELINE_FIELDS = ("intercept", "slope", "slope_se")
DRAW_FIELDS = ("replication", "position", "source_row")
REPLICATE_FIELDS = ("replication", "intercept", "slope", "slope_se", "pivot")
JACKKNIFE_FIELDS = ("omitted_row", "intercept", "slope", "slope_se")
INTERVAL_FIELDS = ("parameter", "estimate", "bootstrap_mean", "bootstrap_se", "bias", "bias_correction", "acceleration", "normal_lower", "normal_upper", "percentile_lower", "percentile_upper", "bc_probability_lower", "bc_probability_upper", "bc_lower", "bc_upper", "bca_probability_lower", "bca_probability_upper", "bca_lower", "bca_upper")
BOOTSTRAP_T_FIELDS = ("null_slope", "boot_wald", "model_wald", "lower_critical", "upper_critical", "lower", "upper", "reject_boot_wald", "reject_percentile_t")
ARTIFACTS = ("source.csv", "run.csv", "baseline.csv", "draws.csv", "replicates.csv", "jackknife.csv", "intervals.csv", "bootstrap_t.csv")
MASK = (1 << 64) - 1


def rows(path):
  with path.open(newline="") as stream:
    return list(csv.DictReader(stream))


def close(actual, expected, label, tolerance=3e-8):
  actual, expected = float(actual), float(expected)
  if not math.isfinite(actual) or not math.isfinite(expected) or abs(actual - expected) > tolerance * (1 + abs(expected)):
    raise ValueError(f"{label}: {actual!r} != {expected!r}")


class Xoshiro256PlusPlus:
  def __init__(self, seed):
    seed &= MASK; self.state = []
    for _ in range(4):
      seed = (seed + 0x9E3779B97F4A7C15) & MASK
      value = (seed ^ (seed >> 30)) * 0xBF58476D1CE4E5B9 & MASK
      value = (value ^ (value >> 27)) * 0x94D049BB133111EB & MASK
      self.state.append(value ^ (value >> 31))

  @staticmethod
  def rotate_left(value, shift):
    return ((value << shift) | (value >> (64 - shift))) & MASK

  def next_u64(self):
    s0, s1, s2, s3 = self.state
    result = (self.rotate_left((s0 + s3) & MASK, 23) + s0) & MASK
    t = (s1 << 17) & MASK
    s2 ^= s0; s3 ^= s1; s1 ^= s2; s0 ^= s3; s2 ^= t
    s3 = self.rotate_left(s3, 45)
    self.state = [s0, s1, s2, s3]
    return result


def source_audit(author):
  for name, digest in AUTHOR_SHA256.items():
    path = author / name
    if not path.is_file() or hashlib.sha256(path.read_bytes()).hexdigest() != digest:
      raise ValueError(f"{name}: author SHA-256 mismatch")
  program = (author / "mma07p4boot.do").read_text(errors="replace")
  for fact in ("global numobs \"40\"", "set seed 10105", "global breps \"999\"", "bootstrap \"probit y x\""):
    if fact not in program:
      raise ValueError(f"author source fact missing: {fact}")
  source = []
  for line in (author / "mma07p4boot.asc").read_text().splitlines():
    if line.strip():
      values = line.split()
      if len(values) != 2:
        raise ValueError("author ASC schema changed")
      source.append((int(values[0]), float(values[1])))
  if len(source) != OBS or any(y not in (0, 1) or not math.isfinite(x) for y, x in source):
    raise ValueError("author source sample changed")
  return source, (author / "mma07p4boot.txt").read_text(errors="replace")


def schema(path, fields):
  data = rows(path)
  if not data or tuple(data[0]) != fields:
    raise ValueError(f"{path.name}: schema changed")
  return data


def expected_draws(replications):
  rng = Xoshiro256PlusPlus(SEED); zone = MASK - MASK % OBS
  result = []
  for replication in range(1, replications + 1):
    for position in range(1, OBS + 1):
      while True:
        word = rng.next_u64()
        if word < zone:
          result.append((replication, position, word % OBS + 1)); break
  return result


def check_source(path, source):
  data = schema(path, SOURCE_FIELDS)
  if len(data) != OBS:
    raise ValueError("source row count changed")
  for index, (row, (y, x)) in enumerate(zip(data, source, strict=True), 1):
    if int(row["source_row"]) != index or int(row["y"]) != y or float(row["x"]) != x:
      raise ValueError(f"source mismatch at row {index}")


def check_draws(path, expected):
  data = schema(path, DRAW_FIELDS)
  if len(data) != len(expected):
    raise ValueError("bootstrap draw count changed")
  for index, (row, value) in enumerate(zip(data, expected, strict=True), 1):
    if tuple(int(row[field]) for field in DRAW_FIELDS) != value:
      raise ValueError(f"independent draw mismatch at row {index}")


def compare_reference(native, reference, replications):
  specs = (("baseline.csv", BASELINE_FIELDS), ("replicates.csv", REPLICATE_FIELDS), ("jackknife.csv", JACKKNIFE_FIELDS), ("intervals.csv", INTERVAL_FIELDS), ("bootstrap_t.csv", BOOTSTRAP_T_FIELDS))
  for name, fields in specs:
    actual, expected = schema(native / name, fields), schema(reference / name, fields)
    if len(actual) != len(expected):
      raise ValueError(f"{name}: R row count differs")
    for index, (a, e) in enumerate(zip(actual, expected, strict=True), 1):
      for field in fields:
        if field in ("parameter",):
          if a[field] != e[field]:
            raise ValueError(f"{name} row {index} {field} differs from R")
        elif field in ("replication", "omitted_row"):
          if int(float(a[field])) != int(float(e[field])):
            raise ValueError(f"{name} row {index} {field} differs from R")
        elif field in ("reject_boot_wald", "reject_percentile_t"):
          normalize = lambda value: value.strip().lower() in ("1", "true")
          if normalize(a[field]) != normalize(e[field]):
            raise ValueError(f"{name} row {index} {field} differs from R")
        else:
          close(a[field], e[field], f"{name} row {index} {field}", 4e-7)


def check_baseline(path):
  data = schema(path, BASELINE_FIELDS)
  if len(data) != 1 or any(not math.isfinite(float(data[0][field])) for field in BASELINE_FIELDS):
    raise ValueError("baseline malformed")
  return data[0]


def check_replica_identities(root, baseline, replications):
  reps = schema(root / "replicates.csv", REPLICATE_FIELDS)
  if len(reps) != replications or [int(row["replication"]) for row in reps] != list(range(1, replications + 1)):
    raise ValueError("replicate order changed")
  base_slope = float(baseline["slope"]); pivots = []
  for row in reps:
    slope, se = float(row["slope"]), float(row["slope_se"])
    if se <= 0 or not all(math.isfinite(v) for v in (slope, se)):
      raise ValueError("replicate fit is nonfinite")
    pivot = (slope - base_slope) / se
    close(row["pivot"], pivot, f"replicate pivot {row['replication']}", 4e-7)
    pivots.append(pivot)
  jack = schema(root / "jackknife.csv", JACKKNIFE_FIELDS)
  if len(jack) != OBS or [int(row["omitted_row"]) for row in jack] != list(range(1, OBS + 1)):
    raise ValueError("jackknife order changed")
  return reps, jack, pivots


def type2(values, probability):
  values = sorted(values); rank = len(values) * probability
  position = math.ceil(rank) - 1
  return (values[position] + values[position + 1]) / 2 if rank == position + 1 else values[position]


def check_bootstrap_t(root, baseline, pivots):
  row = schema(root / "bootstrap_t.csv", BOOTSTRAP_T_FIELDS)
  if len(row) != 1:
    raise ValueError("bootstrap_t row count changed")
  row = row[0]; slope = float(baseline["slope"]); model_se = float(baseline["slope_se"])
  slopes = [float(r["slope"]) for r in schema(root / "replicates.csv", REPLICATE_FIELDS)]
  bootstrap_mean = sum(slopes) / len(slopes)
  bootstrap_se = math.sqrt(sum((value - bootstrap_mean) ** 2 for value in slopes) / (len(pivots) - 1))
  lower, upper = type2(pivots, .025), type2(pivots, .975)
  expected = (1.0, (slope - 1) / bootstrap_se, (slope - 1) / model_se, lower, upper, slope - upper * model_se, slope - lower * model_se, abs((slope - 1) / bootstrap_se) > 1.96, not (slope - upper * model_se <= 1 <= slope - lower * model_se))
  for field, value in zip(BOOTSTRAP_T_FIELDS, expected, strict=True):
    if field in ("reject_boot_wald", "reject_percentile_t"):
      actual = row[field].strip().lower() in ("1", "true")
      if actual != bool(value):
        raise ValueError(f"bootstrap_t {field} changed")
    else:
      close(row[field], value, f"bootstrap_t {field}", 4e-7)


def controls(binary, author, root):
  occupied = root / "occupied"; occupied.mkdir(); sentinel = occupied / "sentinel.txt"; sentinel.write_text("preserve\n")
  result = subprocess.run([str(binary), str(author / "mma07p4boot.asc"), str(occupied)], capture_output=True, text=True)
  if result.returncode == 0 or "already exists" not in result.stdout + result.stderr or sentinel.read_text() != "preserve\n":
    raise ValueError("occupied output was not preserved")
  if any((occupied / name).exists() for name in ARTIFACTS):
    raise ValueError("occupied output received artifacts")
  invalid = root / "invalid"
  result = subprocess.run([str(binary), str(author / "mma07p4boot.asc"), str(invalid), "1"], capture_output=True, text=True)
  if result.returncode == 0 or invalid.exists():
    raise ValueError("invalid replication count published output")


def replay(binary, author, root):
  first, second = root / "replay_a", root / "replay_b"
  for output in (first, second):
    result = subprocess.run([str(binary), str(author / "mma07p4boot.asc"), str(output), "7"], capture_output=True, text=True)
    if result.returncode != 0:
      raise ValueError(f"small replay failed: {result.stderr}")
  for name in ARTIFACTS:
    if (first / name).read_bytes() != (second / name).read_bytes():
      raise ValueError(f"replay {name} is not byte-identical")


def historical(log):
  result = {}
  for name, pattern in (("baseline_slope", r"Probit slope estimate is:\s+([-.\d]+)"), ("bootstrap_se", r"Bootstrap standard estimate is:\s+([-.\d]+)"), ("wald", r"Wald statistic \(no refinement\) is:\s+([-.\d]+)"), ("percentile_t", r"Lower 2\.5 and upper 2\.5 percentile of coeff b for z:\s+([-.\d]+)\s+and\s+([-.\d]+)")):
    match = re.search(pattern, log)
    if not match:
      raise ValueError(f"historical extract missing: {name}")
    result[name] = tuple(float(value) for value in match.groups())
  return result


def main():
  parser = argparse.ArgumentParser(description=__doc__)
  parser.add_argument("binary", type=Path); parser.add_argument("author_directory", type=Path); parser.add_argument("fresh_output_directory", type=Path)
  args = parser.parse_args(); binary, author, output = args.binary.resolve(), args.author_directory.resolve(), args.fresh_output_directory.resolve()
  if output.exists():
    raise ValueError(f"fresh output already exists: {output}")
  source, log = source_audit(author)
  result = subprocess.run([str(binary), str(author / "mma07p4boot.asc"), str(output)], capture_output=True, text=True)
  if result.returncode != 0:
    raise RuntimeError(result.stderr or result.stdout)
  baseline = check_baseline(output / "baseline.csv")
  run = schema(output / "run.csv", ("observations", "replications", "seed"))[0]
  replications = int(run["replications"])
  if (int(run["observations"]), int(run["seed"])) != (OBS, SEED):
    raise ValueError("run metadata changed")
  check_source(output / "source.csv", source)
  check_draws(output / "draws.csv", expected_draws(replications))
  reps, jack, pivots = check_replica_identities(output, baseline, replications)
  reference = output / "reference"
  subprocess.run(["Rscript", str(HERE / "reference.R"), str(output / "source.csv"), str(output / "draws.csv"), str(reference)], check=True)
  compare_reference(output, reference, replications)
  check_bootstrap_t(output, baseline, pivots)
  controls(binary, author, output); replay(binary, author, output)
  extracted = historical(log)
  close(baseline["slope"], extracted["baseline_slope"][0], "author baseline slope", 2e-7)
  print(f"PASS: {replications} independent rejection draws, baseline/source/jackknife, replicate pivots, intervals and bootstrap-t, R comparison, replay and failure guards")
  print("Historical author extract (old bootstrap RNG; no parity claim):", extracted)


if __name__ == "__main__":
  main()
