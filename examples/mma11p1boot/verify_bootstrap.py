#!/usr/bin/env python3
"""Independently audit the Chapter 11 exponential pairs bootstrap."""

import argparse
import csv
import hashlib
import math
from pathlib import Path
import re
import subprocess


HERE = Path(__file__).resolve().parent
SEED = 20001
ROWS = 50
DEFAULT_REPLICATIONS = 999
ARTIFACTS = ("source.csv", "baseline.csv", "run.csv", "draws.csv", "replicates.csv", "table.csv", "intervals.csv")
SOURCE_FIELDS = ("source_row", "duration", "x", "z")
BASELINE_FIELDS = ("parameter", "estimate", "standard_error")
RUN_FIELDS = ("observations", "replications", "seed", "normalized_log_likelihood", "duration_log_likelihood")
DRAW_FIELDS = ("replication", "position", "source_row")
REPLICATE_FIELDS = ("replication", "bx", "bz", "se_x", "se_z", "t_x", "t_z")
TABLE_FIELDS = ("quantity", "mean", "sd", "min", "p01", "p05", "p10", "p25", "p50", "p75", "p90", "p95", "p99", "max", "p025", "p975")
INTERVAL_FIELDS = ("bootstrap_se", "bias", "wald", "t_observed", "t_abs_cutoff", "percentile_lower", "percentile_upper", "bootstrap_t_lower", "bootstrap_t_upper", "author_plus_lower", "author_plus_upper")
AUTHOR_SHA256 = {
  "mma11p1boot.asc": "95c884678cb0de722f7d7cff6cc27bc5fde3b5ce2b99a39ffedc7b9c36f36696",
  "mma11p1boot.do": "28ef25525e32c947ceedcf24b23e7e178054ca0b1001d24d272a8a02806b4ed2",
  "mma11p1boot.txt": "9afdb905a8b22587f69af96883c17832f66cd63b9236ee6129c190d0714055d9",
}
MASK = (1 << 64) - 1


def rows(path):
  with path.open(newline="") as stream:
    return list(csv.DictReader(stream))


def close(actual, expected, label, tolerance=3e-8):
  actual, expected = float(actual), float(expected)
  if not math.isfinite(actual) or not math.isfinite(expected) or abs(actual - expected) > tolerance * (1 + abs(expected)):
    raise ValueError(f"{label}: {actual!r} != {expected!r}")


class Xoshiro256PlusPlus:
  """rand_xoshiro's seed_from_u64 SplitMix64 expansion and xoshiro256++."""

  def __init__(self, seed):
    seed &= MASK
    self.state = []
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
    s2 ^= s0
    s3 ^= s1
    s1 ^= s2
    s0 ^= s3
    s2 ^= t
    s3 = self.rotate_left(s3, 45)
    self.state = [s0, s1, s2, s3]
    return result


def draws(replications, observations=ROWS, seed=SEED):
  rng = Xoshiro256PlusPlus(seed)
  maximum = MASK
  zone = maximum - maximum % observations
  result = []
  for replication in range(1, replications + 1):
    for position in range(1, observations + 1):
      while True:
        word = rng.next_u64()
        if word < zone:
          result.append((replication, position, word % observations + 1))
          break
  return result


def source_audit(author):
  for name, digest in AUTHOR_SHA256.items():
    path = author / name
    if not path.is_file() or hashlib.sha256(path.read_bytes()).hexdigest() != digest:
      raise ValueError(f"{name}: author SHA-256 mismatch")
  program = (author / "mma11p1boot.do").read_text(errors="replace")
  for fact in ("set obs 50", "set seed 10001", "global breps = 999", "set seed 20001", 'bs "ereg y x z"'):
    if fact not in program:
      raise ValueError(f"author source fact missing: {fact}")
  source = []
  for line in (author / "mma11p1boot.asc").read_text().splitlines():
    if line.strip():
      values = line.split()
      if len(values) != 3:
        raise ValueError("author ASC schema changed")
      source.append(tuple(float(value) for value in values))
  if len(source) != ROWS or any(y <= 0 or not all(math.isfinite(v) for v in row) for row in source for y in [row[0]]):
    raise ValueError("author source sample changed")
  return source, (author / "mma11p1boot.txt").read_text(errors="replace")


def check_csv_schema(path, fields):
  data = rows(path)
  if not data or tuple(data[0]) != fields:
    raise ValueError(f"{path.name}: schema changed")
  return data


def check_source(path, source):
  data = check_csv_schema(path, SOURCE_FIELDS)
  if len(data) != len(source):
    raise ValueError("source.csv row count changed")
  for index, (row, expected) in enumerate(zip(data, source, strict=True), 1):
    if int(row["source_row"]) != index:
      raise ValueError("source row order changed")
    for field, value in zip(SOURCE_FIELDS[1:], expected, strict=True):
      if float(row[field]) != value:
        raise ValueError(f"source value changed at row {index} {field}")


def check_baseline(path):
  data = check_csv_schema(path, BASELINE_FIELDS)
  if [row["parameter"] for row in data] != ["x", "z", "intercept"]:
    raise ValueError("baseline parameter order changed")
  for row in data:
    if not all(math.isfinite(float(row[field])) for field in BASELINE_FIELDS[1:]):
      raise ValueError("baseline contains a nonfinite value")
  return data


def check_draws(path, expected):
  data = check_csv_schema(path, DRAW_FIELDS)
  if len(data) != len(expected):
    raise ValueError("draw count changed")
  for index, (row, value) in enumerate(zip(data, expected), 1):
    actual = tuple(int(row[field]) for field in DRAW_FIELDS)
    if actual != value:
      raise ValueError(f"independent RNG draw mismatch at row {index}: {actual} != {value}")


def check_replicates(path, replications):
  data = check_csv_schema(path, REPLICATE_FIELDS)
  if len(data) != replications:
    raise ValueError("replicate count changed")
  for index, row in enumerate(data, 1):
    if int(row["replication"]) != index or any(not math.isfinite(float(row[field])) for field in REPLICATE_FIELDS[1:]):
      raise ValueError(f"replicate {index} is malformed")
  return data


def type2(sorted_values, thousandths):
  rank = len(sorted_values) * thousandths
  position = (rank + 999) // 1000 - 1
  if rank % 1000 == 0:
    return (sorted_values[position] + sorted_values[position + 1]) / 2
  return sorted_values[position]


def moments(values):
  mean = sum(values) / len(values)
  return mean, math.sqrt(sum((value - mean) ** 2 for value in values) / (len(values) - 1))


def check_independent_summaries(root, baseline, replicate_rows):
  original_z, original_se_z = float(baseline[1]["estimate"]), float(baseline[1]["standard_error"])
  coeff_z = [float(row["bz"]) for row in replicate_rows]
  pivot_z = [float(row["t_z"]) for row in replicate_rows]
  sorted_coeff, sorted_pivot = sorted(coeff_z), sorted(pivot_z)
  abs_pivot = sorted(abs(value) for value in pivot_z)
  table = check_csv_schema(root / "table.csv", TABLE_FIELDS)
  if [row["quantity"] for row in table] != ["coefficient_z", "pivot_z"]:
    raise ValueError("table quantity order changed")
  for row, values in zip(table, (sorted_coeff, sorted_pivot), strict=True):
    mean, sd = moments(values)
    expected = [mean, sd, values[0], *(type2(values, q) for q in (10, 50, 100, 250, 500, 750, 900, 950, 990)), values[-1], type2(values, 25), type2(values, 975)]
    for field, value in zip(TABLE_FIELDS[1:], expected, strict=True):
      close(row[field], value, f"table {row['quantity']} {field}", 2e-10)
  mean, bootstrap_se = moments(coeff_z)
  q_lo, q_hi = type2(sorted_pivot, 25), type2(sorted_pivot, 975)
  expected = [bootstrap_se, mean - original_z, original_z / bootstrap_se, original_z / original_se_z,
              type2(abs_pivot, 950), type2(sorted_coeff, 25), type2(sorted_coeff, 975),
              original_z - q_hi * original_se_z, original_z - q_lo * original_se_z,
              original_z + q_lo * original_se_z, original_z + q_hi * original_se_z]
  intervals = check_csv_schema(root / "intervals.csv", INTERVAL_FIELDS)
  if len(intervals) != 1:
    raise ValueError("intervals.csv row count changed")
  for field, value in zip(INTERVAL_FIELDS, expected, strict=True):
    close(intervals[0][field], value, f"intervals {field}", 2e-10)
  return original_z, original_se_z


def check_run(path, replications, baseline, source):
  data = check_csv_schema(path, RUN_FIELDS)
  if len(data) != 1:
    raise ValueError("run.csv row count changed")
  row = data[0]
  if (int(row["observations"]), int(row["replications"]), int(row["seed"])) != (len(source), replications, SEED):
    raise ValueError("run metadata changed")
  for field in RUN_FIELDS[3:]:
    if not math.isfinite(float(row[field])):
      raise ValueError("run likelihood is nonfinite")
  # The normalized fit is the Poisson event likelihood with log(duration) as
  # a fixed exposure; the duration likelihood subtracts that constant.
  normalized = math.fsum(math.log(y) - x * float(baseline[0]["estimate"]) - z * float(baseline[1]["estimate"]) - float(baseline[2]["estimate"]) - y * math.exp(-x * float(baseline[0]["estimate"]) - z * float(baseline[1]["estimate"]) - float(baseline[2]["estimate"])) for y, x, z in source)
  duration = normalized - math.fsum(math.log(y) for y, _, _ in source)
  close(row["normalized_log_likelihood"], normalized, "normalized log likelihood", 3e-8)
  close(row["duration_log_likelihood"], duration, "duration log likelihood", 3e-8)


def compare_outputs(native, reference, replications):
  for name, fields in (("baseline.csv", BASELINE_FIELDS), ("run.csv", RUN_FIELDS), ("replicates.csv", REPLICATE_FIELDS), ("table.csv", TABLE_FIELDS), ("intervals.csv", INTERVAL_FIELDS)):
    actual, expected = check_csv_schema(native / name, fields), check_csv_schema(reference / name, fields)
    if len(actual) != len(expected):
      raise ValueError(f"{name}: row count differs from R")
    for index, (a, e) in enumerate(zip(actual, expected), 1):
      for field in fields:
        if field in ("parameter", "quantity"):
          if a[field] != e[field]:
            raise ValueError(f"{name} row {index} {field} differs from R")
        elif field in ("observations", "replications", "seed", "replication"):
          if int(a[field]) != int(e[field]):
            raise ValueError(f"{name} row {index} {field} differs from R")
        else:
          close(a[field], e[field], f"{name} row {index} {field}")
  if len(rows(native / "draws.csv")) != replications * ROWS:
    raise ValueError("draws.csv count changed")


def invoke(binary, input_path, output, replications=None):
  command = [str(binary), str(input_path), str(output)]
  if replications is not None:
    command.append(str(replications))
  return subprocess.run(command, capture_output=True, text=True)


def controls(binary, input_path, root):
  occupied = root / "occupied"
  occupied.mkdir()
  sentinel = occupied / "sentinel.txt"
  sentinel.write_text("preserve\n")
  result = invoke(binary, input_path, occupied, 3)
  if result.returncode == 0 or "already exists" not in result.stdout + result.stderr or sentinel.read_text() != "preserve\n":
    raise ValueError("occupied output directory was not preserved")
  if any((occupied / name).exists() for name in ARTIFACTS):
    raise ValueError("occupied output directory received artifacts")
  invalid = root / "invalid_count"
  result = invoke(binary, input_path, invalid, 1)
  if result.returncode == 0 or invalid.exists():
    raise ValueError("invalid replication count published output")


def replay(binary, input_path, root):
  first, second = root / "replay_a", root / "replay_b"
  for output in (first, second):
    result = invoke(binary, input_path, output, 7)
    if result.returncode != 0:
      raise ValueError(f"small deterministic replay failed: {result.stderr}")
  for name in ARTIFACTS:
    if (first / name).read_bytes() != (second / name).read_bytes():
      raise ValueError(f"small replay {name} is not byte-identical")


def historical_extract(log):
  patterns = {
    "baseline": r"Coefficients\s+bx:\s+([-.\d]+)\s+and bz:\s+([-.\d]+)",
    "baseline_se": r"Standard error sex:\s+([-.\d]+)\s+and sez:\s+([-.\d]+)",
    "bootstrap_se": r"Bootstrap estimate of standard error:\s+([-.\d]+)",
    "percentile_t": r"Lower 2\.5 and upper 2\.5 percentile of ttest on z:\s+([-.\d]+)\s+and\s+([-.\d]+)",
    "percentile_t_interval": r"Percentile-t interval lower and upper bounds:\s+\(([-.\d]+),([-.\d]+)\)",
  }
  result = {}
  for name, pattern in patterns.items():
    match = re.search(pattern, log)
    if not match:
      raise ValueError(f"historical log extract missing: {name}")
    result[name] = tuple(float(value) for value in match.groups())
  return result


def main():
  parser = argparse.ArgumentParser(description=__doc__)
  parser.add_argument("binary", type=Path)
  parser.add_argument("author_directory", type=Path)
  parser.add_argument("fresh_output_directory", type=Path)
  args = parser.parse_args()
  binary, author, output = args.binary.resolve(), args.author_directory.resolve(), args.fresh_output_directory.resolve()
  if output.exists():
    raise ValueError(f"fresh output directory already exists: {output}")
  source, log = source_audit(author)
  result = invoke(binary, author / "mma11p1boot.asc", output)
  if result.returncode != 0:
    raise RuntimeError(result.stderr or result.stdout)
  baseline = check_baseline(output / "baseline.csv")
  run_data = rows(output / "run.csv")
  replications = int(run_data[0]["replications"])
  check_source(output / "source.csv", source)
  check_draws(output / "draws.csv", draws(replications))
  replicates = check_replicates(output / "replicates.csv", replications)
  check_run(output / "run.csv", replications, baseline, source)
  check_independent_summaries(output, baseline, replicates)
  reference = output / "reference"
  subprocess.run(["Rscript", str(HERE / "reference.R"), str(output / "source.csv"), str(output / "draws.csv"), str(reference)], check=True)
  compare_outputs(output, reference, replications)
  controls(binary, author / "mma11p1boot.asc", output)
  replay(binary, author / "mma11p1boot.asc", output)
  historical = historical_extract(log)
  print(f"PASS: {replications} independent rejection draws, {len(replicates)} replicate fits, all baseline/table/interval fields and R comparison, byte-identical small replay, no-clobber/count guards")
  print("Historical author extract:", "; ".join(f"{name}={values}" for name, values in historical.items()))


if __name__ == "__main__":
  main()
