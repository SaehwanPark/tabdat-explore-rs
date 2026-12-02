#!/usr/bin/env python3
"""Independently audit the Chapter 26 measurement-error logit simulation."""

import argparse
import csv
import gzip
import hashlib
import math
from pathlib import Path
import re
import subprocess
import tempfile
from statistics import NormalDist


HERE = Path(__file__).resolve().parent
RATIOS = (0.0, 0.04, 0.25, 1.0, 4.0, 9.0)
TRUE_INTERCEPT, TRUE_SLOPE = 1.0, 2.0
DRAW_FIELDS = ("replicate", "row", "latent", "noise_u", "response_u")
FIT_FIELDS = (
  "replicate", "noise_signal_ratio", "observations", "events",
  "intercept", "slope", "log_likelihood",
)
SUMMARY_FIELDS = (
  "noise_signal_ratio", "observations", "replications", "seed",
  "mean_intercept", "intercept_sd", "intercept_mcse", "mean_slope",
  "slope_sd", "slope_mcse", "slope_to_true", "mean_paired_slope_change",
  "paired_slope_change_mcse",
)
AUTHOR_SHA256 = {
  "mma26p1melogit.do": "eee4a85c8a8a19fb149f6c67f5697ade88049c08e233e86ed9dab505428f510b",
  "mma26p1melogit.txt": "f0f2734ca9bfa4ba0ad2a4aa87a51dbb74aa8ba7b9aa8005431504dbc090d533",
}
MASK = (1 << 64) - 1


def rows(path):
  with path.open(newline="") as stream:
    return list(csv.DictReader(stream))


def close(actual, expected, label, tolerance=3e-9):
  actual, expected = float(actual), float(expected)
  if not math.isfinite(actual) or not math.isfinite(expected) or abs(actual - expected) > tolerance * (1 + abs(expected)):
    raise ValueError(f"{label}: {actual!r} != {expected!r}")


class Xoshiro256PlusPlus:
  """rand_xoshiro 0.7's seed_from_u64 and xoshiro256++ transition."""

  def __init__(self, seed):
    seed &= MASK
    self.state = []
    for _ in range(4):
      seed = (seed + 0x9E3779B97F4A7C15) & MASK
      value = seed
      value = ((value ^ (value >> 30)) * 0xBF58476D1CE4E5B9) & MASK
      value = ((value ^ (value >> 27)) * 0x94D049BB133111EB) & MASK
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

  def open_uniform(self):
    return ((self.next_u64() >> 12) + 0.5) * 2.0 ** -52


def write_draw_stream(path, rows_per_replication, replications, seed):
  rng = Xoshiro256PlusPlus(seed)
  with gzip.open(path, "wt", newline="") as stream:
    writer = csv.writer(stream, lineterminator="\n")
    writer.writerow(DRAW_FIELDS)
    for replicate in range(1, replications + 1):
      for row in range(1, rows_per_replication + 1):
        latent = rng.open_uniform()
        noise_u = rng.open_uniform()
        response_u = rng.open_uniform()
        writer.writerow((replicate, row, format(latent, ".17g"),
                         format(noise_u, ".17g"), format(response_u, ".17g")))


def validate_draw_stream(path, rows_per_replication, replications, seed):
  """Check stream order, exact draws, and common outcomes shared across ratios."""
  rng = Xoshiro256PlusPlus(seed)
  events = []
  normal = NormalDist()
  with gzip.open(path, "rt", newline="") as stream:
    reader = csv.DictReader(stream)
    if tuple(reader.fieldnames or ()) != DRAW_FIELDS:
      raise ValueError(f"source header is not {DRAW_FIELDS!r}")
    count = 0
    for replicate in range(1, replications + 1):
      current_events = 0
      for row in range(1, rows_per_replication + 1):
        try:
          actual = next(reader)
        except StopIteration as error:
          raise ValueError("source stream ended early") from error
        expected = (replicate, row, rng.open_uniform(), rng.open_uniform(), rng.open_uniform())
        if (int(actual["replicate"]), int(actual["row"])) != expected[:2]:
          raise ValueError("source replicate/row order changed")
        values = tuple(float(actual[field]) for field in DRAW_FIELDS[2:])
        if values != expected[2:] or not all(0.0 < value < 1.0 for value in values):
          raise ValueError(f"independent source draw mismatch at {replicate},{row}")
        latent, noise_u, response_u = values
        if not math.isfinite(normal.inv_cdf(noise_u)):
          raise ValueError("nonfinite normal measurement-error draw")
        logistic_error = math.log(response_u) - math.log1p(-response_u)
        if TRUE_INTERCEPT + TRUE_SLOPE * latent + logistic_error > 0.0:
          current_events += 1
        count += 1
      events.append(current_events)
    if next(reader, None) is not None or count != rows_per_replication * replications:
      raise ValueError("source stream has extra or missing rows")
  if any(event in (0, rows_per_replication) for event in events):
    raise ValueError("source DGP contains a constant response")
  return events


def invoke(binary, output, rows_per_replication, replications, seed):
  return subprocess.run(
    [str(binary), str(output), str(rows_per_replication), str(replications), str(seed)],
    capture_output=True, text=True,
  )


def check_replica_files(native, reference, rows_per_replication, replications, event_counts):
  expected = rows(reference)
  actual = rows(native / "replicates.csv")
  if [*actual[0]] != list(FIT_FIELDS) or [*expected[0]] != list(FIT_FIELDS):
    raise ValueError("replicate CSV header changed")
  if len(actual) != len(expected) or len(actual) != replications * len(RATIOS):
    raise ValueError("incorrect number of replicate fits")
  for index, (got, ref) in enumerate(zip(actual, expected)):
    replicate = index // len(RATIOS) + 1
    ratio = RATIOS[index % len(RATIOS)]
    if int(got["replicate"]) != replicate or int(ref["replicate"]) != replicate:
      raise ValueError("replicate order changed")
    if float(got["noise_signal_ratio"]) != ratio or float(ref["noise_signal_ratio"]) != ratio:
      raise ValueError("noise-to-signal ratio order changed")
    if int(got["observations"]) != rows_per_replication or int(ref["observations"]) != rows_per_replication:
      raise ValueError("observation count changed")
    if int(got["events"]) != event_counts[replicate - 1] or int(ref["events"]) != event_counts[replicate - 1]:
      raise ValueError(f"response DGP changed in replication {replicate}")
    for field in ("intercept", "slope", "log_likelihood"):
      close(got[field], ref[field], f"replicate {replicate} ratio {ratio} {field}")
  return expected


def moments(values):
  values = list(values)
  mean = math.fsum(values) / len(values)
  sd = math.sqrt(math.fsum((value - mean) ** 2 for value in values) / (len(values) - 1))
  return mean, sd, sd / math.sqrt(len(values))


def expected_summaries(fits, rows_per_replication, replications, seed):
  by_ratio = {ratio: [] for ratio in RATIOS}
  for fit in fits:
    by_ratio[float(fit["noise_signal_ratio"])].append(fit)
  baseline = {int(fit["replicate"]): float(fit["slope"]) for fit in by_ratio[0.0]}
  result = []
  for ratio in RATIOS:
    values = by_ratio[ratio]
    intercept, intercept_sd, intercept_mcse = moments(float(row["intercept"]) for row in values)
    slope, slope_sd, slope_mcse = moments(float(row["slope"]) for row in values)
    changes = [float(row["slope"]) - baseline[int(row["replicate"])] for row in values]
    change, _, change_mcse = moments(changes)
    result.append({
      "noise_signal_ratio": ratio, "observations": rows_per_replication,
      "replications": replications, "seed": str(seed),
      "mean_intercept": intercept, "intercept_sd": intercept_sd,
      "intercept_mcse": intercept_mcse, "mean_slope": slope,
      "slope_sd": slope_sd, "slope_mcse": slope_mcse,
      "slope_to_true": slope / TRUE_SLOPE,
      "mean_paired_slope_change": change,
      "paired_slope_change_mcse": change_mcse,
    })
  return result


def check_summary(native, fits, rows_per_replication, replications, seed):
  actual = rows(native / "summary.csv")
  if not actual or [*actual[0]] != list(SUMMARY_FIELDS):
    raise ValueError("summary CSV header changed")
  expected = expected_summaries(fits, rows_per_replication, replications, seed)
  if len(actual) != len(expected):
    raise ValueError("incorrect number of summary rows")
  for row, reference in zip(actual, expected):
    if float(row["noise_signal_ratio"]) != reference["noise_signal_ratio"]:
      raise ValueError("summary ratio order changed")
    for field in ("observations", "replications", "seed"):
      if str(row[field]) != str(reference[field]):
        raise ValueError(f"summary {field} changed")
    for field in SUMMARY_FIELDS[4:]:
      close(row[field], reference[field], f"summary ratio {reference['noise_signal_ratio']} {field}", 5e-9)
  return actual


def author_means(author):
  for name, digest in AUTHOR_SHA256.items():
    path = author / name
    if not path.is_file() or hashlib.sha256(path.read_bytes()).hexdigest() != digest:
      raise ValueError(f"{name}: author SHA-256 mismatch")
  source = (author / "mma26p1melogit.do").read_text(errors="replace")
  if "THIS PROGRAM DIFFERS FROM THE PROGRAM THAT CREATED THE TABLE" not in source:
    raise ValueError("author source correction note is missing")
  text = (author / "mma26p1melogit.txt").read_text(errors="replace")
  pattern = re.compile(
    r"Noise signal ratio\s*=\s*([.\d]+).*?"
    r"average intercept:\s*([-.\d]+).*?average slope:\s*([-.\d]+)", re.S,
  )
  values = [(float(ratio), float(intercept), float(slope)) for ratio, intercept, slope in pattern.findall(text)]
  if values != [(0.0, 1.001142, 2.006731), (0.04, 1.0385504, 1.9206708),
                (0.25, 1.1899225, 1.574053), (1.0, 1.4583385, 0.96397709),
                (4.0, 1.7166347, 0.37955568), (9.0, 1.8010852, 0.18867516)]:
    raise ValueError("author log means are incomplete or changed")
  return values


def check_controls(binary, parent):
  with tempfile.TemporaryDirectory(dir=parent) as temporary:
    temporary = Path(temporary)
    occupied = temporary / "occupied"
    occupied.mkdir()
    sentinel = occupied / "sentinel"
    sentinel.write_text("preserve me\n")
    result = invoke(binary, occupied, 3, 2, 0)
    if (result.returncode == 0 or "already exists" not in result.stderr
        or sentinel.read_text() != "preserve me\n"):
      raise ValueError("occupied output directory was overwritten")

    failed = temporary / "failed"
    result = invoke(binary, failed, 3, 2, 0)
    if (result.returncode == 0 or "replication 1" not in result.stderr
        or "possible separation" not in result.stderr or failed.exists()):
      raise ValueError("separated fit did not fail before creating output")

    first, second = temporary / "replay-1", temporary / "replay-2"
    if invoke(binary, first, 120, 3, 10101).returncode or invoke(binary, second, 120, 3, 10101).returncode:
      raise ValueError("small deterministic replay failed")
    for name in ("replicates.csv", "summary.csv"):
      if (first / name).read_bytes() != (second / name).read_bytes():
        raise ValueError(f"small replay changed {name}")


def main():
  parser = argparse.ArgumentParser(description=__doc__)
  parser.add_argument("binary", type=Path)
  parser.add_argument("author_directory", type=Path)
  parser.add_argument("fresh_output_directory", type=Path)
  args = parser.parse_args()
  binary = args.binary.resolve()
  author = args.author_directory.resolve()
  output = args.fresh_output_directory.resolve()
  if not binary.is_file():
    raise ValueError(f"missing executable: {binary}")
  if output.exists():
    raise ValueError(f"fresh output directory already exists: {output}")
  author_values = author_means(author)
  output.mkdir()

  rows_per_replication, replications, seed = 1000, 1000, 10101
  stream = output / "independent_uniforms.csv.gz"
  write_draw_stream(stream, rows_per_replication, replications, seed)
  event_counts = validate_draw_stream(stream, rows_per_replication, replications, seed)
  native = output / "native"
  result = invoke(binary, native, rows_per_replication, replications, seed)
  if result.returncode:
    raise RuntimeError(result.stderr.strip() or result.stdout.strip() or "native simulation failed")
  reference = output / "reference_replicates.csv"
  subprocess.run(["Rscript", str(HERE / "reference.R"), str(stream), str(reference)], check=True)
  r_fits = check_replica_files(native, reference, rows_per_replication, replications, event_counts)
  summaries = check_summary(native, r_fits, rows_per_replication, replications, seed)
  check_controls(binary, output)

  native_means = {float(row["noise_signal_ratio"]): float(row["mean_slope"]) for row in summaries}
  print(f"PASS: {len(r_fits)} native/R logit fits and {len(summaries)} summaries; "
        f"{rows_per_replication * replications:,} exact open-uniform source rows")
  print("Historical Stata and seeded native means")
  for ratio, author_intercept, author_slope in author_values:
    actual = next(row for row in summaries if float(row["noise_signal_ratio"]) == ratio)
    print(f"  ratio {ratio:g}: intercept {author_intercept:.8g} vs native {float(actual['mean_intercept']):.8g}; "
          f"slope {author_slope:.8g} vs native {native_means[ratio]:.8g}")


if __name__ == "__main__":
  main()
