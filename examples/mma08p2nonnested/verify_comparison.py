#!/usr/bin/env python3
"""Independently audit the Chapter 8 overlapping Poisson model comparison."""

import argparse
import csv
import hashlib
import math
from pathlib import Path
import re
import subprocess
from statistics import NormalDist


HERE = Path(__file__).resolve().parent
OBS, SIMULATIONS, SEED = 100, 10_000, 10_101
MASK = (1 << 64) - 1
AUTHOR_SHA256 = {
  "mma08p2nonnested.asc": "b2508c62fffb221800890bf11b689da29c2cfc2b2a6fb37fa40828dd00b5a551",
  "mma08p2nonnested.do": "e79668cbef2b80b6a8f6d52cd4e1387066f39effebc4030de59fd8737537d72a",
  "mma08p2nonnested.txt": "df393887a52de38dcb749537b513f5d3cc23ffb8a4872312975b579aefc42f28",
}
SOURCE_FIELDS = ("source_row", "y", "x2", "x3", "x2sq", "x3sq")
MODEL_FIELDS = ("model", "observations", "parameters", "intercept", "slope", "quadratic", "log_likelihood", "aic", "bic", "caic")
RATIO_FIELDS = ("source_row", "mean_f", "mean_g", "log_ratio", "score_f0", "score_f1", "score_g0", "score_g1", "score_g2")
WEIGHT_FIELDS = ("index", "signed_eigenvalue", "vuong_weight", "author_weight")
DRAW_FIELDS = ("simulation", "vuong_weighted_sum", "author_weighted_sum")
TEST_FIELDS = ("lr", "omega_squared", "distinguishability_statistic", "simulations", "seed", "vuong_tail_hits", "vuong_p", "vuong_critical_95", "author_tail_hits", "author_p", "author_critical_95", "normal_z", "normal_p")
ARTIFACTS = ("source.csv", "models.csv", "ratios.csv", "weights.csv", "draws.csv", "tests.csv")


def rows(path):
  with path.open(newline="") as stream:
    return list(csv.DictReader(stream))


def close(actual, expected, label, tolerance=3e-7):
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
    self.state = [s0, s1, s2, self.rotate_left(s3, 45)]
    return result

  def open_uniform(self):
    return ((self.next_u64() >> 12) + 0.5) * 2.0 ** -52


def schema(path, fields):
  data = rows(path)
  if not data or tuple(data[0]) != fields:
    raise ValueError(f"{path.name}: schema changed")
  return data


def solve(matrix, vector):
  n = len(vector)
  work = [list(row) + [value] for row, value in zip(matrix, vector, strict=True)]
  for column in range(n):
    pivot = max(range(column, n), key=lambda row: abs(work[row][column]))
    if abs(work[pivot][column]) < 1e-14:
      raise ValueError("singular Poisson information matrix")
    work[column], work[pivot] = work[pivot], work[column]
    scale = work[column][column]
    work[column] = [value / scale for value in work[column]]
    for row in range(n):
      if row == column:
        continue
      scale = work[row][column]
      work[row] = [a - scale * b for a, b in zip(work[row], work[column], strict=True)]
  return [work[row][-1] for row in range(n)]


def inverse(matrix):
  n = len(matrix)
  return [solve(matrix, [float(i == j) for i in range(n)]) for j in range(n)]


def matmul(left, right):
  return [[math.fsum(left[i][k] * right[k][j] for k in range(len(right))) for j in range(len(right[0]))] for i in range(len(left))]


def transpose(matrix):
  return [list(column) for column in zip(*matrix)]


def poisson_fit(y, design):
  p = len(design[0]); parameters = [0.0] * p
  for _ in range(100):
    eta = [math.fsum(a * b for a, b in zip(row, parameters, strict=True)) for row in design]
    means = [math.exp(value) for value in eta]
    score = [math.fsum(row[j] * (outcome - mean) for row, outcome, mean in zip(design, y, means, strict=True)) for j in range(p)]
    information = [[math.fsum(mean * row[i] * row[j] for row, mean in zip(design, means, strict=True)) for j in range(p)] for i in range(p)]
    step = solve(information, score)
    parameters = [a + b for a, b in zip(parameters, step, strict=True)]
    if max(abs(value) for value in step) < 1e-13:
      break
  eta = [math.fsum(a * b for a, b in zip(row, parameters, strict=True)) for row in design]
  means = [math.exp(value) for value in eta]
  log_likelihood = math.fsum(outcome * value - mean - math.lgamma(outcome + 1) for outcome, value, mean in zip(y, eta, means, strict=True))
  return parameters, means, log_likelihood


def source_audit(author):
  for name, digest in AUTHOR_SHA256.items():
    path = author / name
    if not path.is_file() or hashlib.sha256(path.read_bytes()).hexdigest() != digest:
      raise ValueError(f"{name}: author SHA-256 mismatch")
  program = (author / "mma08p2nonnested.do").read_text(errors="replace")
  for fact in ("set seed 10001", "set obs 100", "rndpoix(mupoiss)", "global XLISTMODEL1 x2", "global XLISTMODEL2 x3 x3sq"):
    if fact not in program:
      raise ValueError(f"author source fact missing: {fact}")
  source = []
  for line in (author / "mma08p2nonnested.asc").read_text().splitlines():
    if line.strip():
      values = line.split()
      if len(values) != 5:
        raise ValueError("author source schema changed")
      y, x2, x3, x2sq, x3sq = int(values[0]), *(float(v) for v in values[1:])
      source.append((y, x2, x3, x2sq, x3sq))
  if len(source) != OBS or any(y < 0 or not all(math.isfinite(value) for value in row[1:]) for row in source):
    raise ValueError("author source sample changed")
  return source, (author / "mma08p2nonnested.txt").read_text(errors="replace")


def check_source(path, source):
  data = schema(path, SOURCE_FIELDS)
  if len(data) != OBS:
    raise ValueError("source row count changed")
  for index, (row, values) in enumerate(zip(data, source, strict=True), 1):
    if int(row["source_row"]) != index or int(row["y"]) != values[0]:
      raise ValueError(f"source key mismatch at row {index}")
    for field, expected in zip(SOURCE_FIELDS[2:], values[1:], strict=True):
      if float(row[field]) != expected:
        raise ValueError(f"source {field} mismatch at row {index}")


def independent_fit(root, source):
  y = [row[0] for row in source]
  xf = [[1.0, row[1]] for row in source]
  xg = [[1.0, row[2], row[4]] for row in source]
  pf, mf, llf = poisson_fit(y, xf); pg, mg, llg = poisson_fit(y, xg)
  return (pf, mf, llf, xf), (pg, mg, llg, xg)


def check_models(path, fits):
  data = schema(path, MODEL_FIELDS)
  if [row["model"] for row in data] != ["f", "g"]:
    raise ValueError("model order changed")
  for row, (name, fit) in zip(data, zip(("f", "g"), fits, strict=True), strict=True):
    parameters, _, log_likelihood, _ = fit
    if int(row["observations"]) != OBS or int(row["parameters"]) != len(parameters):
      raise ValueError(f"model {name} metadata changed")
    for field, expected in (("intercept", parameters[0]), ("slope", parameters[1]), ("log_likelihood", log_likelihood), ("aic", -2 * log_likelihood + 2 * len(parameters)), ("bic", -2 * log_likelihood + math.log(OBS) * len(parameters)), ("caic", -2 * log_likelihood + (1 + math.log(OBS)) * len(parameters))):
      close(row[field], expected, f"model {name} {field}")
    if name == "f":
      if row["quadratic"] != "":
        raise ValueError("model f quadratic should be blank")
    else:
      close(row["quadratic"], parameters[2], "model g quadratic")
  return data


def check_ratios(path, source, fits):
  data = schema(path, RATIO_FIELDS)
  if len(data) != OBS:
    raise ValueError("ratio row count changed")
  (pf, mf, _, xf), (pg, mg, _, xg) = fits
  y = [row[0] for row in source]
  for index, (row, outcome, mu_f, mu_g, row_f, row_g) in enumerate(zip(data, y, mf, mg, xf, xg, strict=True), 1):
    if int(row["source_row"]) != index:
      raise ValueError("ratio order changed")
    log_f = outcome * math.log(mu_f) - mu_f - math.lgamma(outcome + 1)
    log_g = outcome * math.log(mu_g) - mu_g - math.lgamma(outcome + 1)
    values = (mu_f, mu_g, log_f - log_g, outcome - mu_f, (outcome - mu_f) * row_f[1], outcome - mu_g, (outcome - mu_g) * row_g[1], (outcome - mu_g) * row_g[2])
    for field, value in zip(RATIO_FIELDS[1:], values, strict=True):
      close(row[field], value, f"ratio row {index} {field}")


def independent_weights(fits):
  blocks = []
  for parameters, means, _, design in fits:
    scores = [[(outcome - mean) * value for value in row] for outcome, mean, row in zip(SOURCE_Y, means, design, strict=True)]
    information = [[math.fsum(mean * row[i] * row[j] for row, mean in zip(design, means, strict=True)) for j in range(len(design[0]))] for i in range(len(design[0]))]
    bread = inverse(information)
    meat = [[math.fsum(score[i] * score[j] for score in scores) for j in range(len(scores[0]))] for i in range(len(scores[0]))]
    blocks.append((scores, information, meat, bread))
    
  joined = [left + right for left, right in zip(blocks[0][0], blocks[1][0], strict=True)]
  cross = [[math.fsum(row[i] * row[j] for row in joined) for j in range(5)] for i in range(5)]
  canonical_block = [[0.0] * 5 for _ in range(5)]
  author_block = [[0.0] * 5 for _ in range(5)]
  for i in range(2):
    for j in range(2):
      canonical_block[i][j] = author_block[i][j] = blocks[0][3][i][j]
  for i in range(3):
    for j in range(3):
      canonical_block[i + 2][j + 2] = -blocks[1][3][i][j]
      author_block[i + 2][j + 2] = blocks[1][3][i][j]
  return matmul(cross, canonical_block), matmul(cross, author_block)


def write_uniforms(path):
  rng = Xoshiro256PlusPlus(SEED)
  with path.open("w", newline="") as stream:
    writer = csv.writer(stream, lineterminator="\n"); writer.writerow(("simulation", "u1", "u2", "u3", "u4", "u5"))
    for simulation in range(1, SIMULATIONS + 1):
      writer.writerow((simulation, *(format(rng.open_uniform(), ".17g") for _ in range(5))))


def expected_draws(weights):
  rng = Xoshiro256PlusPlus(SEED); normal = NormalDist()
  for simulation in range(1, SIMULATIONS + 1):
    squares = [normal.inv_cdf(rng.open_uniform()) ** 2 for _ in range(5)]
    yield simulation, math.fsum(weight * square for weight, square in zip(weights, squares, strict=True))


def matrix_power_trace(matrix, power):
  result = [[float(i == j) for j in range(len(matrix))] for i in range(len(matrix))]
  for _ in range(power):
    result = matmul(result, matrix)
  return math.fsum(result[i][i] for i in range(len(matrix)))


def check_weights(path, matrices):
  data = schema(path, WEIGHT_FIELDS)
  if len(data) != 5 or [int(row["index"]) for row in data] != list(range(1, 6)):
    raise ValueError("weight row order changed")
  signed = [float(row["signed_eigenvalue"]) for row in data]
  if signed != sorted(signed):
    raise ValueError("signed eigenvalues are not ascending")
  vuong = [float(row["vuong_weight"]) for row in data]
  author = [float(row["author_weight"]) for row in data]
  if author != sorted(author):
    raise ValueError("author eigenvalues are not ascending")
  for index, (actual, expected) in enumerate(zip(vuong, (value * value for value in signed), strict=True), 1):
    close(actual, expected, f"Vuong eigenvalue square {index}", 3e-7)
  for power in range(1, 6):
    close(sum(value ** power for value in signed), matrix_power_trace(matrices[0], power), f"canonical eigen trace power {power}", 3e-5)
    close(sum(value ** power for value in author), matrix_power_trace(matrices[1], power), f"author eigen trace power {power}", 3e-5)
  return data


def check_draws(path, weights):
  data = schema(path, DRAW_FIELDS)
  if len(data) != SIMULATIONS:
    raise ValueError("simulation row count changed")
  vuong = [float(row["vuong_weight"]) for row in weights]
  author = [float(row["author_weight"]) for row in weights]
  rng = Xoshiro256PlusPlus(SEED); normal = NormalDist()
  for index, row in enumerate(data, 1):
    if int(row["simulation"]) != index:
      raise ValueError("simulation order changed")
    squares = [normal.inv_cdf(rng.open_uniform()) ** 2 for _ in range(5)]
    close(row["vuong_weighted_sum"], math.fsum(a * b for a, b in zip(vuong, squares, strict=True)), f"draw {index} Vuong", 3e-5)
    close(row["author_weighted_sum"], math.fsum(a * b for a, b in zip(author, squares, strict=True)), f"draw {index} author", 3e-5)


def critical_95(values):
  rank_units = 95 * len(values)
  rank, remainder = divmod(rank_units, 100)
  if remainder:
    return values[rank]
  return 0.5 * (values[rank - 1] + values[rank])


def check_tests(path, fits, weights):
  data = schema(path, TEST_FIELDS)
  if len(data) != 1:
    raise ValueError("tests row count changed")
  row = data[0]; (pf, mf, llf, xf), (pg, mg, llg, xg) = fits
  y = SOURCE_Y
  ratios = [outcome * math.log(a) - a - (outcome * math.log(b) - b) for outcome, a, b in zip(y, mf, mg, strict=True)]
  lr = math.fsum(ratios); omega = math.fsum(value * value for value in ratios) / OBS - (lr / OBS) ** 2; statistic = OBS * omega
  draws_v, draws_a = [], []
  rng = Xoshiro256PlusPlus(SEED); normal = NormalDist(); vuong = [float(r["vuong_weight"]) for r in weights]; author = [float(r["author_weight"]) for r in weights]
  for _ in range(SIMULATIONS):
    squares = [normal.inv_cdf(rng.open_uniform()) ** 2 for _ in range(5)]
    draws_v.append(math.fsum(a * b for a, b in zip(vuong, squares, strict=True))); draws_a.append(math.fsum(a * b for a, b in zip(author, squares, strict=True)))
  critical_v, critical_a = critical_95(sorted(draws_v)), critical_95(sorted(draws_a))
  tail_v, tail_a = sum(value >= statistic for value in draws_v), sum(value >= statistic for value in draws_a)
  for field, value in (("lr", lr), ("omega_squared", omega), ("distinguishability_statistic", statistic), ("vuong_critical_95", critical_v), ("author_critical_95", critical_a)):
    close(row[field], value, field, 4e-5)
  if int(row["simulations"]) != SIMULATIONS or int(row["seed"]) != SEED or int(row["vuong_tail_hits"]) != tail_v or int(row["author_tail_hits"]) != tail_a:
    raise ValueError("simulation metadata or tail counts changed")
  close(row["vuong_p"], tail_v / SIMULATIONS, "Vuong p", 4e-5); close(row["author_p"], tail_a / SIMULATIONS, "author p", 4e-5)
  normal_z = lr / math.sqrt(statistic); normal_p = math.erfc(abs(normal_z) / math.sqrt(2))
  if statistic > critical_v:
    close(row["normal_z"], normal_z, "normal z", 2e-6); close(row["normal_p"], normal_p, "normal p", 2e-6)
  elif row["normal_z"] != "" or row["normal_p"] != "":
    raise ValueError("normal stage was not gated")


def compare_reference(native, reference):
  for name, fields in (("source.csv", SOURCE_FIELDS), ("models.csv", MODEL_FIELDS), ("ratios.csv", RATIO_FIELDS), ("weights.csv", WEIGHT_FIELDS), ("draws.csv", DRAW_FIELDS), ("tests.csv", TEST_FIELDS)):
    actual, expected = schema(native / name, fields), schema(reference / name, fields)
    if len(actual) != len(expected):
      raise ValueError(f"{name}: R count differs")
    for index, (left, right) in enumerate(zip(actual, expected, strict=True), 1):
      for field in fields:
        if field in ("model",):
          if left[field] != right[field]: raise ValueError(f"{name} row {index} {field} differs")
        elif field in ("source_row", "index", "simulation", "observations", "parameters", "simulations", "seed", "vuong_tail_hits", "author_tail_hits"):
          if int(left[field]) != int(right[field]): raise ValueError(f"{name} row {index} {field} differs")
        elif left[field] == "" or right[field] == "":
          if left[field] != right[field]: raise ValueError(f"{name} row {index} {field} blankness differs")
        else:
          close(left[field], right[field], f"{name} row {index} {field}", 3e-9)


def historical(log, models, tests):
  checks = []
  expected_lr = re.search(r"LR =\s+([-+.\d]+)\s+and llf =\s+([-+.\d]+)\s+llg =\s+([-+.\d]+)", log)
  expected_omega = re.search(r"N\*omegahatsq =\s+([-+.\d]+)", log)
  expected_z = re.search(r"TLR is N\[0,1\]\. Here TLR =\s+([-+.\d]+)", log)
  expected_p = re.search(r"Two-tailed test p-value:\s+([-+.\d]+)", log)
  if not all((expected_lr, expected_omega, expected_z, expected_p)):
    raise ValueError("historical comparison output missing")
  model_values = [(float(models[i]["log_likelihood"]), float(models[i]["aic"])) for i in range(2)]
  checks.extend((abs(model_values[0][0] - float(expected_lr.group(2))), abs(model_values[1][0] - float(expected_lr.group(3)))))
  checks.extend((abs(float(tests[0]["lr"]) - float(expected_lr.group(1))), abs(float(tests[0]["distinguishability_statistic"]) - float(expected_omega.group(1))), abs(float(tests[0]["normal_z"]) - float(expected_z.group(1))), abs(float(tests[0]["normal_p"]) - float(expected_p.group(1)))))
  discrepancy = max(checks)
  if discrepancy > 1e-5:
    raise ValueError(f"historical displayed discrepancy too large: {discrepancy}")
  return discrepancy


def controls(binary, author, root):
  occupied = root / "occupied"; occupied.mkdir(); sentinel = occupied / "sentinel.txt"; sentinel.write_text("preserve\n")
  result = subprocess.run([str(binary), str(author / "mma08p2nonnested.asc"), str(occupied), "20"], capture_output=True, text=True)
  if result.returncode == 0 or "already exists" not in result.stdout + result.stderr or sentinel.read_text() != "preserve\n" or any((occupied / name).exists() for name in ARTIFACTS):
    raise ValueError("occupied output was not preserved")
  malformed = root / "malformed.asc"; malformed.write_text("1 0 0 0 0\nnot numeric\n")
  invalid = root / "invalid"; result = subprocess.run([str(binary), str(malformed), str(invalid), "20"], capture_output=True, text=True)
  if result.returncode == 0 or invalid.exists():
    raise ValueError("malformed source published output")

  coincident = root / "coincident.asc"
  with coincident.open("w") as stream:
    for i in range(16):
      y, x2, x3 = 2 * (i % 2), (i // 2) % 2, (i // 2) % 3
      stream.write(f"{y} {x2} {x3} {x2*x2} {x3*x3}\n")
  retained = root / "coincident"
  subprocess.run(
    [str(binary), str(coincident), str(retained), "64"], check=True, capture_output=True, text=True,
  )
  tests = schema(retained / "tests.csv", TEST_FIELDS)[0]
  if float(tests["vuong_p"]) != 1 or tests["normal_z"] or tests["normal_p"]:
    raise ValueError("coincident fits should withhold the normal stage")


def replay(binary, author, root):
  first, second = root / "replay_a", root / "replay_b"
  for output in (first, second):
    result = subprocess.run([str(binary), str(author / "mma08p2nonnested.asc"), str(output), "20"], capture_output=True, text=True)
    if result.returncode != 0: raise ValueError(f"replay failed: {result.stderr}")
  for name in ARTIFACTS:
    if (first / name).read_bytes() != (second / name).read_bytes(): raise ValueError(f"replay {name} is not byte-identical")


def main():
  parser = argparse.ArgumentParser(description=__doc__)
  parser.add_argument("binary", type=Path); parser.add_argument("author_directory", type=Path); parser.add_argument("fresh_output_directory", type=Path)
  args = parser.parse_args(); binary, author, output = args.binary.resolve(), args.author_directory.resolve(), args.fresh_output_directory.resolve()
  if output.exists(): raise ValueError(f"fresh output exists: {output}")
  source, log = source_audit(author)
  global SOURCE_Y
  SOURCE_Y = [row[0] for row in source]
  result = subprocess.run([str(binary), str(author / "mma08p2nonnested.asc"), str(output)], capture_output=True, text=True)
  if result.returncode != 0: raise RuntimeError(result.stderr or result.stdout)
  check_source(output / "source.csv", source)
  fits = independent_fit(output, source)
  models = check_models(output / "models.csv", fits)
  check_ratios(output / "ratios.csv", source, fits)
  matrices = independent_weights(fits)
  weights = check_weights(output / "weights.csv", matrices)
  check_draws(output / "draws.csv", weights)
  check_tests(output / "tests.csv", fits, weights)
  uniforms = output / "uniforms.csv"; write_uniforms(uniforms)
  reference = output / "reference"
  subprocess.run(["Rscript", str(HERE / "reference.R"), str(author / "mma08p2nonnested.asc"), str(uniforms), str(reference)], check=True)
  compare_reference(output, reference)
  discrepancy = historical(log, models, schema(output / "tests.csv", TEST_FIELDS))
  controls(binary, author, output); replay(binary, author, output)
  print(f"PASS: 100 source rows, independent Poisson fits/scores, eigenvalues, seeded weighted simulations, gated normal test, R comparison, replay and failure guards; max historical discrepancy {discrepancy:.3g}")


if __name__ == "__main__":
  main()
