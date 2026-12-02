#!/usr/bin/env python3
"""Independently audit the Chapter 7 probit Wald Monte Carlo workflow."""

import argparse
import csv
import hashlib
import math
from pathlib import Path
import re
import subprocess
import sys
from statistics import NormalDist

from audit_density import verify_density


HERE = Path(__file__).resolve().parent
SEED, ROWS, REQUESTED = 10101, 40, 10_000
STAGES = (("null", 1.0), ("alternative", 2.0), ("postfile_null", 1.0))
AUTHOR_SHA256 = {
  "mma07p3montecarlo.do": "d2764c6bba0a88abd6f655777e37a865fb5db97db57473afe718640ca5515e08",
  "mma07p3montecarlo.txt": "1a8a39328c9f214d176eef012136a92933c0b9361074ba72ffaa6910115829a2",
}
SAMPLE_FIELDS = ("stage", "replication", "source_row", "x", "y")
REPLICATE_FIELDS = ("stage", "replication", "events", "outcome_mean", "outcome_variance", "status", "intercept", "slope", "se", "wald")
RUN_FIELDS = ("stage", "true_slope", "rows", "requested", "attempted", "usable", "constant", "separated", "failed_at", "seed")
SUMMARY_FIELDS = ("stage", "mean_slope", "sd_slope", "mean_se", "mean_wald", "sd_wald")
QUANTILE_FIELDS = ("distribution", "probability", "quantile")
REJECTION_FIELDS = ("alpha", "critical_z", "null_rejections", "actual_size", "actual_size_mcse", "alternative_rejections", "actual_power", "actual_power_mcse", "asymptotic_ncp", "asymptotic_power", "author_rule_size", "author_rule_power")
ARTIFACTS = ("samples.csv", "replicates.csv", "run.csv", "summary.csv", "quantiles.csv", "rejection.csv")
sys.path.insert(0, str(HERE.parent / "mma26p1melogit"))
from verify_measurement_error import Xoshiro256PlusPlus
NORMAL = NormalDist()


def rows(path):
  with path.open(newline="") as stream:
    return list(csv.DictReader(stream))


def close(actual, expected, label, tolerance=3e-8):
  actual, expected = float(actual), float(expected)
  if not math.isfinite(actual) or not math.isfinite(expected) or abs(actual - expected) > tolerance * (1 + abs(expected)):
    raise ValueError(f"{label}: {actual!r} != {expected!r}")


def source_audit(author):
  for name, digest in AUTHOR_SHA256.items():
    path = author / name
    if not path.is_file() or hashlib.sha256(path.read_bytes()).hexdigest() != digest:
      raise ValueError(f"{name}: author SHA-256 mismatch")
  program = (author / "mma07p3montecarlo.do").read_text(errors="replace")
  for fact in ("set seed 10101", 'global numobs "40"', 'global numsims "10000"', 'simulate "simprobit 1"', 'simulate "simprobit 2"', "postfile"):
    if fact not in program:
      raise ValueError(f"author source fact missing: {fact}")
  return (author / "mma07p3montecarlo.txt").read_text(errors="replace")


def schema(path, fields):
  data = rows(path)
  if not data or tuple(data[0]) != fields:
    raise ValueError(f"{path.name}: schema changed")
  return data


def write_uniforms(path, attempted):
  rng = Xoshiro256PlusPlus(SEED)
  with path.open("w", newline="") as stream:
    writer = csv.writer(stream, lineterminator="\n")
    writer.writerow(("stage", "replication", "source_row", "x_u", "error_u"))
    for (stage, _), count in zip(STAGES, attempted, strict=True):
      for replication in range(1, count + 1):
        xs = [rng.open_uniform() for _ in range(ROWS)]
        errors = [rng.open_uniform() for _ in range(ROWS)]
        for source_row, (x_u, error_u) in enumerate(zip(xs, errors, strict=True), 1):
          writer.writerow((stage, replication, source_row, format(x_u, ".17g"), format(error_u, ".17g")))


def expected_samples(attempted):
  rng = Xoshiro256PlusPlus(SEED)
  for (stage, true_slope), count in zip(STAGES, attempted, strict=True):
    for replication in range(1, count + 1):
      x = [NORMAL.inv_cdf(rng.open_uniform()) for _ in range(ROWS)]
      error = [NORMAL.inv_cdf(rng.open_uniform()) for _ in range(ROWS)]
      for source_row, (value, latent) in enumerate(zip(x, error, strict=True), 1):
        yield stage, replication, source_row, value, int(true_slope * value + latent > 0.0)


def classification(x_values, y_values):
  events = sum(y_values)
  mean = events / ROWS
  variance = mean * (1 - mean) * ROWS / (ROWS - 1)
  if events in (0, ROWS):
    status = "constant"
  else:
    zero = [x for x, y in zip(x_values, y_values, strict=True) if y == 0]
    one = [x for x, y in zip(x_values, y_values, strict=True) if y == 1]
    status = "separated" if max(zero) <= min(one) or max(one) <= min(zero) else "ok"
  return events, mean, variance, status


def check_samples(native, reference, attempted):
  native_file, reference_file = (native / "samples.csv").open(newline=""), (reference / "samples.csv").open(newline="")
  left, right = csv.DictReader(native_file), csv.DictReader(reference_file)
  if tuple(left.fieldnames or ()) != SAMPLE_FIELDS or tuple(right.fieldnames or ()) != SAMPLE_FIELDS:
    raise ValueError("samples.csv schema changed")
  metadata = []
  current = None
  xs, ys = [], []
  count = 0
  for expected, actual, ref in zip(expected_samples(attempted), left, right, strict=True):
    stage, replication, source_row, x, y = expected
    key = (stage, replication)
    if current != key:
      if current is not None:
        metadata.append((current[0], current[1], *classification(xs, ys)))
      current, xs, ys, count = key, [], [], 0
    if (actual["stage"], ref["stage"]) != (stage, stage) or int(actual["replication"]) != replication or int(ref["replication"]) != replication or int(actual["source_row"]) != source_row or int(ref["source_row"]) != source_row:
      raise ValueError(f"sample key mismatch at {stage},{replication},{source_row}")
    if int(actual["y"]) != y or int(ref["y"]) != y:
      raise ValueError(f"sample outcome mismatch at {stage},{replication},{source_row}")
    close(actual["x"], x, f"native sample x {stage},{replication},{source_row}", 2e-9)
    close(ref["x"], x, f"R sample x {stage},{replication},{source_row}", 2e-9)
    close(actual["x"], ref["x"], f"sample x native/R {stage},{replication},{source_row}", 2e-9)
    xs.append(x); ys.append(y); count += 1
  if count != ROWS or next(left, None) is not None or next(right, None) is not None:
    raise ValueError("samples.csv count or order changed")
  metadata.append((current[0], current[1], *classification(xs, ys)))
  native_file.close(); reference_file.close()
  return metadata


def check_replicates(native, reference, metadata):
  left_file, right_file = (native / "replicates.csv").open(newline=""), (reference / "replicates.csv").open(newline="")
  left, right = csv.DictReader(left_file), csv.DictReader(right_file)
  if tuple(left.fieldnames or ()) != REPLICATE_FIELDS or tuple(right.fieldnames or ()) != REPLICATE_FIELDS:
    raise ValueError("replicates.csv schema changed")
  fits = {stage: [] for stage, _ in STAGES}
  for expected, actual, ref in zip(metadata, left, right, strict=True):
    stage, replication, events, mean, variance, status = expected
    for row, label in ((actual, "native"), (ref, "R")):
      if row["stage"] != stage or int(row["replication"]) != replication or int(row["events"]) != events or row["status"] != status:
        raise ValueError(f"{label} replicate metadata mismatch at {stage},{replication}")
      close(row["outcome_mean"], mean, f"{label} outcome mean {stage},{replication}")
      close(row["outcome_variance"], variance, f"{label} outcome variance {stage},{replication}")
    if status == "ok":
      values = []
      for field in ("intercept", "slope", "se", "wald"):
        close(actual[field], ref[field], f"fit native/R {stage},{replication} {field}", 3e-9)
        if not math.isfinite(float(actual[field])):
          raise ValueError("nonfinite fitted value")
        values.append(float(actual[field]))
      fits[stage].append(values)
    elif any(actual[field] or ref[field] for field in ("intercept", "slope", "se", "wald")):
      raise ValueError(f"failed {stage},{replication} has fit fields")
  if next(left, None) is not None or next(right, None) is not None:
    raise ValueError("replicates.csv count changed")
  left_file.close(); right_file.close()
  return fits


def check_run(path, metadata):
  data = schema(path, RUN_FIELDS)
  if [row["stage"] for row in data] != [stage for stage, _ in STAGES] or len(data) != 3:
    raise ValueError("run stage order changed")
  for row, (stage, true_slope) in zip(data, STAGES, strict=True):
    stage_meta = [item for item in metadata if item[0] == stage]
    ok = sum(item[5] == "ok" for item in stage_meta)
    constant = sum(item[5] == "constant" for item in stage_meta)
    separated = sum(item[5] == "separated" for item in stage_meta)
    if (float(row["true_slope"]), int(row["rows"]), int(row["requested"]), int(row["attempted"]), int(row["usable"]), int(row["constant"]), int(row["separated"]), int(row["seed"])) != (true_slope, ROWS, REQUESTED, len(stage_meta), ok, constant, separated, SEED):
      raise ValueError(f"run metadata changed for {stage}")
    failed = row["failed_at"]
    if stage != "postfile_null" and failed:
      raise ValueError(f"unexpected failure marker for {stage}")
    if stage == "postfile_null" and (failed != "5877" or len(stage_meta) != 5877 or stage_meta[-1][5] == "ok"):
      raise ValueError("postfile first failure is not replication 5877")
  if sum(item[5] == "separated" for item in metadata if item[0] == "alternative") != 80:
    raise ValueError("alternative separation count changed")


def type2(values, units):
  values = sorted(values)
  rank = len(values) * units
  position = (rank + 9999) // 10000 - 1
  return (values[position] + values[position + 1]) / 2 if rank % 10000 == 0 else values[position]


def check_summary(path, fits):
  data = schema(path, SUMMARY_FIELDS)
  if [row["stage"] for row in data] != ["null", "alternative"]:
    raise ValueError("summary stage order changed")
  for row in data:
    values = fits[row["stage"]]
    mean_slope = sum(v[1] for v in values) / len(values)
    sd_slope = math.sqrt(sum((v[1] - mean_slope) ** 2 for v in values) / (len(values) - 1))
    mean_se = sum(v[2] for v in values) / len(values)
    mean_wald = sum(v[3] for v in values) / len(values)
    sd_wald = math.sqrt(sum((v[3] - mean_wald) ** 2 for v in values) / (len(values) - 1))
    for field, value in zip(SUMMARY_FIELDS[1:], (mean_slope, sd_slope, mean_se, mean_wald, sd_wald), strict=True):
      close(row[field], value, f"summary {row['stage']} {field}", 3e-8)


def check_quantiles(path, fits):
  data = schema(path, QUANTILE_FIELDS)
  signed = [v[3] for v in fits["null"]]
  absolute = [abs(v) for v in signed]
  expected = [("signed", [250, 9750, 9950]), ("absolute", [80, 90, 95, 99, 8000, 9000, 9500, 9900])]
  position = 0
  for name, probabilities in expected:
    for units in probabilities:
      row = data[position]; position += 1
      if row["distribution"] != name or float(row["probability"]) != units / 10000:
        raise ValueError("quantile order changed")
      close(row["quantile"], type2(signed if name == "signed" else absolute, units), f"quantile {name} {units}", 3e-8)
  if position != len(data):
    raise ValueError("quantile row count changed")


def check_rejection(path, fits, metadata):
  data = schema(path, REJECTION_FIELDS)
  if [float(row["alpha"]) for row in data] != [.01, .05, .10, .20]:
    raise ValueError("rejection alpha order changed")
  null, alternative = fits["null"], fits["alternative"]
  mean_se = sum(v[2] for v in null) / len(null)
  ncp = .5 / (mean_se * mean_se)
  attempted = {stage: sum(item[0] == stage for item in metadata) for stage, _ in STAGES}
  usable = {stage: len(fits[stage]) for stage, _ in STAGES}
  for row in data:
    alpha = float(row["alpha"]); critical = -NORMAL.inv_cdf(alpha / 2)
    counts = [sum(abs(v[3]) > critical for v in values) for values in (null, alternative)]
    rates = [count / len(values) for count, values in zip(counts, (null, alternative), strict=True)]
    expected_power = NORMAL.cdf(math.sqrt(ncp) - critical) + NORMAL.cdf(-math.sqrt(ncp) - critical)
    author_size = (counts[0] + attempted["null"] - usable["null"]) / attempted["null"]
    author_power = (counts[1] + attempted["alternative"] - usable["alternative"]) / attempted["alternative"]
    expected = (critical, counts[0], rates[0], math.sqrt(rates[0] * (1 - rates[0]) / len(null)), counts[1], rates[1], math.sqrt(rates[1] * (1 - rates[1]) / len(alternative)), ncp, expected_power, author_size, author_power)
    for field, value in zip(REJECTION_FIELDS[1:], expected, strict=True):
      if field in ("null_rejections", "alternative_rejections"):
        if int(row[field]) != value:
          raise ValueError(f"rejection {field} changed")
      else:
        close(row[field], value, f"rejection {alpha} {field}", 3e-8)


def controls(binary, root):
  occupied = root / "occupied"; occupied.mkdir(); sentinel = occupied / "sentinel.txt"; sentinel.write_text("preserve\n")
  result = subprocess.run([str(binary), str(occupied)], capture_output=True, text=True)
  if result.returncode == 0 or "already exists" not in result.stdout + result.stderr or sentinel.read_text() != "preserve\n":
    raise ValueError("occupied output was not preserved")
  if any((occupied / name).exists() for name in ARTIFACTS):
    raise ValueError("occupied output received artifacts")
  invalid = root / "invalid"
  result = subprocess.run([str(binary), str(invalid), "1", "40", "10101"], capture_output=True, text=True)
  if result.returncode == 0 or invalid.exists():
    raise ValueError("invalid CLI input published output")
  short = root / "short_samples"
  subprocess.run(
    [str(binary), str(short), "64", "4", "7"], check=True, capture_output=True, text=True,
  )
  wanted = [(64, 23, 6, 35, ""), (64, 10, 6, 48, ""), (2, 1, 0, 1, "2")]
  actual = [
    (*(int(row[field]) for field in ("attempted", "usable", "constant", "separated")), row["failed_at"])
    for row in schema(short / "run.csv", RUN_FIELDS)
  ]
  if actual != wanted:
    raise ValueError("small-sample constant/separation counts changed")


def replay(binary, root):
  first, second = root / "replay_a", root / "replay_b"
  for output in (first, second):
    result = subprocess.run([str(binary), str(output), "8", "40", "10101"], capture_output=True, text=True)
    if result.returncode != 0:
      raise ValueError(f"small replay failed: {result.stderr}")
  for name in ARTIFACTS:
    if (first / name).read_bytes() != (second / name).read_bytes():
      raise ValueError(f"replay {name} is not byte-identical")


def historical(log):
  marker = "* Following gives Actual Power column of Table 7.2"
  _, _, alternative = log.partition('command:      simprobit 2')
  before, _, rates = alternative.partition(marker)
  missing = re.search(r"\((\d+) missing values generated\)", before)
  displays = re.findall(r"^0\.(?:01|05|10|20):\s+(\.\d+)$", rates, re.MULTILINE)[:4]
  if missing is None or tuple(displays) != (".0073", ".2257", ".6077", ".8583"):
    raise ValueError("historical alternative rejection report changed")
  missing_count = int(missing[1])
  if missing_count != 71:
    raise ValueError("historical missing Wald count changed")
  counts = [round(float(value) * REQUESTED) - missing_count for value in displays]
  if counts != [2, 2186, 6006, 8512]:
    raise ValueError("historical usable-fit rejection counts changed")
  print(f"Historical alternative: {missing_count} missing Wald statistics counted as rejections.")
  print(f"Implied usable-fit counts at the four levels: {counts} of {REQUESTED - missing_count}.")


def main():
  parser = argparse.ArgumentParser(description=__doc__)
  parser.add_argument("binary", type=Path); parser.add_argument("author_directory", type=Path); parser.add_argument("fresh_output_directory", type=Path)
  parser.add_argument("--shell", type=Path, help="also audit the native density and SVG")
  args = parser.parse_args(); binary, author, output = args.binary.resolve(), args.author_directory.resolve(), args.fresh_output_directory.resolve()
  if output.exists():
    raise ValueError(f"fresh output already exists: {output}")
  log = source_audit(author)
  result = subprocess.run([str(binary), str(output)], capture_output=True, text=True)
  if result.returncode != 0:
    raise RuntimeError(result.stderr or result.stdout)
  run = schema(output / "run.csv", RUN_FIELDS)
  attempted = [int(row["attempted"]) for row in run]
  if attempted != [REQUESTED, REQUESTED, 5877]:
    raise ValueError("default stage lengths changed")
  uniforms = output / "uniforms.csv"; write_uniforms(uniforms, attempted)
  reference = output / "reference"
  subprocess.run(["Rscript", str(HERE / "reference.R"), str(uniforms), str(reference)], check=True)
  metadata = check_samples(output, reference, attempted)
  fits = check_replicates(output, reference, metadata)
  check_run(output / "run.csv", metadata)
  check_summary(output / "summary.csv", fits)
  check_quantiles(output / "quantiles.csv", fits)
  check_rejection(output / "rejection.csv", fits, metadata)
  controls(binary, output); replay(binary, output)
  if args.shell:
    verify_density(args.shell.resolve(), output, reference)
  print(f"PASS: {len(metadata)} independent replications, {sum(len(v) for v in fits.values())} usable fits, exact stage/source outcomes, R samples/fits, summaries/quantiles/rejections, replay and failure guards")
  historical(log)


if __name__ == "__main__":
  main()
