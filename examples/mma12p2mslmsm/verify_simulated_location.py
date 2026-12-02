#!/usr/bin/env python3
"""Independently audit the Chapter 12 MSL and MSM simulated location example."""

import argparse
import csv
import hashlib
import math
from pathlib import Path
import re
import subprocess
import sys


HERE = Path(__file__).resolve().parent
ASC_NAME = "mma12p2mslmsm.asc"
FIT_FIELDS = (
  "observations", "simulations", "seed", "msl_theta", "msl_log_likelihood",
  "msl_score", "msl_information", "msl_se", "msl_objective_gap", "msm_theta",
  "msm_row_se", "msm_author_se",
)
ROW_FIELDS = (
  "source_row", "u", "e", "y", "msl_log_density", "msl_score",
  "msm_gumbel_mean", "msm_normal_mean", "msm_moment",
)
AUTHOR_SHA256 = {
  ASC_NAME: "1ca74fe22c446c8d10a2779a63f0ee43e7847973803366ef8087c9544b34565b",
  "mma12p2mslmsm.do": "56447311003f6fa8c0cfaaadd1330a081fffaec7e4140c99257240ea423dd56a",
  "mma12p2mslmsm.txt": "735ceb7f235d777ed1c7f5a72873cec26ddd199624779a211693826841ad5c1e",
}

sys.path.insert(0, str(HERE.parent / "mma26p1melogit"))
from verify_measurement_error import Xoshiro256PlusPlus


def rows(path):
  with path.open(newline="") as stream:
    return list(csv.DictReader(stream))


def close(actual, expected, label, tolerance=3e-10):
  actual, expected = float(actual), float(expected)
  if not math.isfinite(actual) or not math.isfinite(expected) or abs(actual - expected) > tolerance * (1 + abs(expected)):
    raise ValueError(f"{label}: {actual!r} != {expected!r}")


def source_rows(author):
  path = author / ASC_NAME
  with path.open() as stream:
    source = [[float(value) for value in line.split()] for line in stream if line.strip()]
  if len(source) != 100 or any(len(row) != 3 for row in source):
    raise ValueError("author ASC source schema changed")
  return source


def write_observations(path, source):
  with path.open("w", newline="") as stream:
    writer = csv.writer(stream, lineterminator="\n")
    writer.writerow(("source_row", "u", "e", "y"))
    for index, row in enumerate(source, 1):
      writer.writerow((index, *(format(value, ".17g") for value in row)))


def gumbel(uniform):
  return -math.log(-math.log(uniform))


def write_simulation_draws(root, simulations):
  msl_rng = Xoshiro256PlusPlus(10101)
  msm_rng = Xoshiro256PlusPlus(10101)
  for _ in range(2 * 100):
    msm_rng.open_uniform()
  msl_path, msm_path = root / "msl_simulations.csv", root / "msm_simulations.csv"
  msl_values, msm_values = [], []
  for simulation in range(1, simulations + 1):
    msl_values.extend((simulation, row, format(gumbel(msl_rng.open_uniform()), ".17g")) for row in range(1, 101))
    gumbels = [format(gumbel(msm_rng.open_uniform()), ".17g") for _ in range(100)]
    uniforms = [format(msm_rng.open_uniform(), ".17g") for _ in range(100)]
    msm_values.extend((simulation, row, gumbels[row - 1], uniforms[row - 1]) for row in range(1, 101))
  with msl_path.open("w", newline="") as msl_stream, msm_path.open("w", newline="") as msm_stream:
    msl_writer, msm_writer = csv.writer(msl_stream, lineterminator="\n"), csv.writer(msm_stream, lineterminator="\n")
    msl_writer.writerow(("simulation", "row", "gumbel"))
    msm_writer.writerow(("simulation", "row", "gumbel", "normal_u"))
    msl_writer.writerows(msl_values)
    msm_writer.writerows(msm_values)
  return msl_path, msm_path


def write_reference_inputs(root, source, simulations):
  observations = root / "observations.csv"
  write_observations(observations, source)
  msl, msm = write_simulation_draws(root, simulations)
  return observations, msl, msm


def check_source_and_rows(native, source, reference):
  actual, expected = rows(native / "rows.csv"), rows(reference / "rows.csv")
  if list(actual[0]) != list(ROW_FIELDS) or list(expected[0]) != list(ROW_FIELDS) or len(actual) != len(source):
    raise ValueError("rows.csv schema or count changed")
  for index, (row, ref, original) in enumerate(zip(actual, expected, source, strict=True), 1):
    if int(float(row["source_row"])) != index or int(float(ref["source_row"])) != index:
      raise ValueError("source row order changed")
    for field, value in zip(("u", "e", "y"), original, strict=True):
      if float(row[field]) != value:
        raise ValueError(f"source value changed at row {index} {field}")
      close(ref[field], value, f"R source row {index} {field}", 1e-12)
    for field in ROW_FIELDS[4:]:
      close(row[field], ref[field], f"row {index} {field}", 3e-10)


def check_fit(native, reference, simulations, source, rows_data):
  actual, expected = rows(native / "fit.csv"), rows(reference / "fit.csv")
  if len(actual) != 1 or len(expected) != 1 or list(actual[0]) != list(FIT_FIELDS) or list(expected[0]) != list(FIT_FIELDS):
    raise ValueError("fit.csv schema or count changed")
  row, ref = actual[0], expected[0]
  if int(float(row["observations"])) != len(source) or int(float(row["simulations"])) != simulations or int(float(row["seed"])) != 10101:
    raise ValueError("fit metadata changed")
  for field in FIT_FIELDS[3:]:
    if field == "msl_objective_gap":
      if not math.isfinite(float(row[field])) or not 0 <= float(row[field]) <= 1e-9:
        raise ValueError("MSL objective gap exceeds 1e-9 or is negative")
      continue
    close(row[field], ref[field], f"fit {field}", 3e-10)
  if float(row["msl_information"]) <= 0 or abs(float(row["msl_score"])) > 1e-9:
    raise ValueError("MSL score or information is invalid")
  moments = [float(item["msm_moment"]) for item in rows_data]
  theta = math.fsum(moments) / len(moments)
  sd = math.sqrt(math.fsum((value - theta) ** 2 for value in moments) / (len(moments) - 1))
  close(row["msm_theta"], theta, "MSM theta", 2e-9)
  close(row["msm_row_se"], sd / math.sqrt(len(moments)), "MSM row SE", 2e-9)
  close(row["msm_author_se"], sd / math.sqrt(simulations), "MSM author SE", 2e-9)
  return float(row["msl_theta"]), float(row["msm_theta"])


def check_msl_global(native, source, msl_path, simulations):
  fit = rows(native / "fit.csv")[0]
  components = [[] for _ in source]
  for row in rows(msl_path):
    components[int(row["row"]) - 1].append(float(row["gumbel"]))
  if any(len(values) != simulations for values in components):
    raise ValueError("MSL component layout changed")
  centers = sorted(value for y, values in zip((row[2] for row in source), components, strict=True) for value in (y - g for g in values))

  def objective_score(theta):
    objective, score = 0.0, 0.0
    for y, values in zip((row[2] for row in source), components, strict=True):
      terms = [math.exp(-0.5 * (y - theta - g) ** 2) for g in values]
      denominator = math.fsum(terms)
      objective += math.log(denominator / simulations / math.sqrt(2 * math.pi))
      score += math.fsum((y - theta - g) * term for g, term in zip(values, terms, strict=True)) / denominator
    return objective, score

  grid = [centers[round(index * (len(centers) - 1) / 400)] for index in range(401)]
  grid_scores = [objective_score(theta)[1] for theta in grid]
  brackets = [(left, right) for left, right, f_left, f_right in zip(grid, grid[1:], grid_scores, grid_scores[1:]) if f_left * f_right <= 0]
  if not brackets:
    raise ValueError("dense MSL component-center grid found no score root")
  roots = []
  for left, right in brackets:
    f_left = objective_score(left)[1]
    f_right = objective_score(right)[1]
    for _ in range(70):
      middle = (left + right) / 2
      f_middle = objective_score(middle)[1]
      if f_left * f_middle <= 0:
        right, f_right = middle, f_middle
      else:
        left, f_left = middle, f_middle
    roots.append((left + right) / 2)
  root_values = [(theta, objective_score(theta)[0]) for theta in roots]
  best_theta, best_objective = max(root_values, key=lambda item: item[1])
  if abs(best_objective - float(fit["msl_log_likelihood"])) > 2e-9 or abs(best_theta - float(fit["msl_theta"])) > 2e-9:
    raise ValueError("native MSL optimum differs from dense independent score roots")
  return len(grid), len(roots), best_objective - float(fit["msl_log_likelihood"])


def historical(author):
  for name, digest in AUTHOR_SHA256.items():
    path = author / name
    if not path.is_file() or hashlib.sha256(path.read_bytes()).hexdigest() != digest:
      raise ValueError(f"{name}: author SHA-256 mismatch")
  program = (author / "mma12p2mslmsm.do").read_text(errors="replace")
  if "global simreps 100" not in program or "global numobs 100" not in program or "set seed 10101" not in program:
    raise ValueError("author source setup changed")
  text = (author / "mma12p2mslmsm.txt").read_text(errors="replace")
  values = {
    "msl_theta": (r"MSL estimator:\s*([-+.\deE]+)", 1.1774557),
    "msl_se": (r"Standard error:\s*([-+.\deE]+)", .14524511),
    "msm_theta": (r"MSM estimator:\s*([-+.\deE]+)", 1.2012178),
    "msm_se": (r"Approximate standard error:\s*([-+.\deE]+)", .16814348),
  }
  parsed = {}
  for name, (pattern, expected) in values.items():
    match = re.search(pattern, text)
    if not match or float(match[1]) != expected:
      raise ValueError(f"historical {name} changed")
    parsed[name] = float(match[1])
  return parsed


def run_case(binary, root, source, simulations, author_path):
  root.mkdir()
  observations, msl, msm = write_reference_inputs(root, source, simulations)
  native = root / "native"
  result = subprocess.run([str(binary), str(author_path), str(native), str(simulations)], capture_output=True, text=True)
  if result.returncode:
    raise RuntimeError(result.stderr.strip() or result.stdout.strip() or "native MSL/MSM failed")
  reference = root / "reference"
  subprocess.run(["Rscript", str(HERE / "reference.R"), str(observations), str(msl), str(msm), str(reference)], check=True)
  check_source_and_rows(native, source, reference)
  rows_data = rows(native / "rows.csv")
  theta = check_fit(native, reference, simulations, source, rows_data)
  global_check = check_msl_global(native, source, msl, simulations)
  return theta, native, global_check


def controls(binary, root, author_path):
  occupied = root / "occupied"
  occupied.mkdir()
  sentinel = occupied / "fit.csv"
  sentinel.write_text("preserve\n")
  result = subprocess.run([str(binary), str(author_path), str(occupied)], capture_output=True, text=True)
  if result.returncode == 0 or "already exists" not in result.stdout + result.stderr or sentinel.read_text() != "preserve\n":
    raise ValueError("occupied output was not preserved")
  invalid = root / "invalid"
  result = subprocess.run([str(binary), str(author_path), str(invalid), "0"], capture_output=True, text=True)
  if result.returncode == 0 or not any(word in result.stdout + result.stderr for word in ("simulation", "positive", "invalid")):
    raise ValueError("invalid simulation count did not fail")
  if invalid.exists():
    raise ValueError("invalid simulation count created an output directory")
  first, second = root / "replay_1", root / "replay_2"
  for directory in (first, second):
    result = subprocess.run([str(binary), str(author_path), str(directory), "17"], capture_output=True, text=True)
    if result.returncode:
      raise RuntimeError("small replay failed")
  for name in ("fit.csv", "rows.csv"):
    if (first / name).read_bytes() != (second / name).read_bytes():
      raise ValueError(f"replay changed {name}")


def main():
  parser = argparse.ArgumentParser(description=__doc__)
  parser.add_argument("binary", type=Path)
  parser.add_argument("author_directory", type=Path)
  parser.add_argument("fresh_output_directory", type=Path)
  args = parser.parse_args()
  author_path = args.author_directory.resolve() / ASC_NAME
  binary, author, output = args.binary.resolve(), args.author_directory.resolve(), args.fresh_output_directory.resolve()
  if output.exists():
    raise ValueError(f"fresh output directory already exists: {output}")
  output.mkdir()
  source = source_rows(author)
  default_theta, _, default_global = run_case(binary, output / "default", source, 100, author_path)
  custom_theta, _, custom_global = run_case(binary, output / "custom", source, 25, author_path)
  if default_theta == custom_theta:
    raise ValueError("S=25 did not produce a distinct MSL/MSM estimand")
  history = historical(author)
  controls(binary, output, author_path)
  print("PASS: source-preserving 100-observation rows, independent MSL/R fit and MSM moments for S=100 and S=25, "
        f"objective/SE gates, dense MSL roots ({default_global[0]}/{default_global[1]}, {custom_global[0]}/{custom_global[1]}), "
        "distinct estimands, replay, and occupied/invalid controls")
  print(f"Historical Stata (separate RNG): MSL theta {history['msl_theta']}, SE {history['msl_se']}; "
        f"MSM theta {history['msm_theta']}, SE {history['msm_se']}")


if __name__ == "__main__":
  main()
