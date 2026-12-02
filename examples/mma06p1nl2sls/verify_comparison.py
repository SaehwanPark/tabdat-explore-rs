#!/usr/bin/env python3
"""Audit the Chapter 6 nonlinear-2SLS native/R comparison."""

import argparse
import csv
import hashlib
import math
from pathlib import Path
import re
import subprocess


HERE = Path(__file__).resolve().parent
OBS = 200
AUTHOR_SHA256 = {
  "mma06p1nl2sls.asc": "9f020786d0ebd2a2b494da94b1e62b43f4c3d061c0468e46031eac77bd1bf68a",
  "mma06p1nl2sls.lim": "991a6faa6452005ad9877cab781dbadfc5a3615a146c4e070bf39d9e578a2ce4",
  "mma06p1nl2sls.out": "c89b52612a3ae0262d2a1225c1cf730de823bd51eb61a595ecd9f290782b8aa8",
  "mma06p2twostage.do": "f77a0e1270d3b16732dfecb5306feaed5d61087c05cd47708b3b29532cbea7c8",
  "mma06p2twostage.txt": "5b65696b9ad8e7ace131c2ac7421a34d31d550d7244f6600adccf1abff12f5ab",
}
SOURCE_FIELDS = ("source_row", "y", "x", "xsq", "z", "zsq", "u", "v")
FIT_FIELDS = ("case", "outcome", "regressor", "instrument", "covariance", "n", "df", "beta", "se", "t", "p", "rss", "r2_uncentered", "r2_centered")
FITTED_FIELDS = ("case", "source_row", "actual", "fitted", "residual")
DIAGNOSTIC_FIELDS = ("metric", "value")
ARTIFACTS = ("source.csv", "fits.csv", "fitted.csv", "diagnostics.csv")
FIT_CASES = ("ols", "ols_hc1", "iv_z", "iv_zsq", "first_x", "first_xsq", "plugin_squared_fit", "projected_xsq")
FIT_STRINGS = {"case", "outcome", "regressor", "instrument", "covariance"}
FIT_INTS = {"n", "df"}
KNOWN = {
  "iv_z": (0.9692581679, None, 0.835618),
  "iv_zsq": (0.9692581679, None, 0.835618),
  "plugin_squared_fit": (1.642465784, 0.17199807, 0.0),
  "projected_xsq": (0.9692581679, 0.10150015, 0.0),
}


def rows(path):
  with path.open(newline="") as stream:
    return list(csv.DictReader(stream))


def close(actual, expected, label, tolerance=4e-7):
  actual, expected = float(actual), float(expected)
  if not math.isfinite(actual) or not math.isfinite(expected) or abs(actual - expected) > tolerance * (1 + abs(expected)):
    raise ValueError(f"{label}: {actual!r} != {expected!r}")


def close_relative(actual, expected, label, tolerance=1e-10):
  actual, expected = float(actual), float(expected)
  if not math.isfinite(actual) or not math.isfinite(expected):
    raise ValueError(f"{label}: nonfinite numeric")
  if expected == 0.0:
    if actual != 0.0:
      raise ValueError(f"{label}: {actual!r} != 0")
  elif abs(actual - expected) > tolerance * abs(expected):
    raise ValueError(f"{label}: {actual!r} != {expected!r}")


def schema(path, fields):
  data = rows(path)
  if not data or tuple(data[0]) != fields:
    raise ValueError(f"{path.name}: schema changed")
  return data


def read_log(path):
  return path.read_bytes().replace(b"\x00", b"").decode("latin1", "replace")


def source_audit(author):
  for name, digest in AUTHOR_SHA256.items():
    path = author / name
    if not path.is_file() or hashlib.sha256(path.read_bytes()).hexdigest() != digest:
      raise ValueError(f"{name}: author SHA-256 mismatch")
  program = (author / "mma06p2twostage.do").read_text(errors="replace")
  for fact in ("infile y x xsq z zsq u v", "regress y xsq, noconstant", "regress x z, noconstant", "regress xsq z, noconstant", "ivreg y (xsq = z), noconstant"):
    if fact not in program:
      raise ValueError(f"author Stata fact missing: {fact}")
  limdep = read_log(author / "mma06p1nl2sls.lim")
  for fact in ("nl2sls", "write; y,x,xsq,z,zsq,u,v", "x = z + v"):
    if fact.lower() not in limdep.lower():
      raise ValueError(f"author LIMDEP fact missing: {fact}")
  source = []
  for line in (author / "mma06p1nl2sls.asc").read_text().splitlines():
    if line.strip():
      values = line.split()
      if len(values) != 7:
        raise ValueError("author source schema changed")
      source.append(tuple(float(value) for value in values))
  if len(source) != OBS or any(not all(math.isfinite(value) for value in row) for row in source):
    raise ValueError("author source sample changed")
  return source, read_log(author / "mma06p1nl2sls.out"), (author / "mma06p2twostage.txt").read_text(errors="replace")


def check_source(path, source):
  data = schema(path, SOURCE_FIELDS)
  if len(data) != OBS:
    raise ValueError("source row count changed")
  for index, (row, values) in enumerate(zip(data, source, strict=True), 1):
    if int(row["source_row"]) != index:
      raise ValueError(f"source row order changed at {index}")
    for field, expected in zip(SOURCE_FIELDS[1:], values, strict=True):
      actual = float(row[field])
      if not math.isfinite(actual) or actual != expected:
        raise ValueError(f"source {field} mismatch at row {index}")


def check_native_file(path, fields, expected_count=None):
  data = schema(path, fields)
  if expected_count is not None and len(data) != expected_count:
    raise ValueError(f"{path.name}: row count changed")
  for index, row in enumerate(data, 1):
    for field, value in row.items():
      if field in ("case", "outcome", "regressor", "instrument", "covariance", "metric"):
        continue
      if value == "":
        raise ValueError(f"{path.name} row {index} {field} unexpectedly blank")
      try:
        numeric = float(value)
      except ValueError as error:
        raise ValueError(f"{path.name} row {index} {field} is not numeric") from error
      if not math.isfinite(numeric):
        raise ValueError(f"{path.name} row {index} {field} is not finite")
  return data


def check_fits(path):
  data = check_native_file(path, FIT_FIELDS, len(FIT_CASES))
  if [row["case"] for row in data] != list(FIT_CASES):
    raise ValueError("fit case order changed")
  for row in data:
    if int(row["n"]) != OBS or int(row["df"]) != OBS - 1:
      raise ValueError(f"{row['case']}: sample degrees of freedom changed")
  for row in data:
    known = KNOWN.get(row["case"])
    if known:
      close(row["beta"], known[0], f"historical {row['case']} coefficient", 3e-6)
      if known[1] is not None:
        close(row["se"], known[1], f"historical {row['case']} standard error", 3e-6)
      if known[2]:
        close(row["r2_centered"], known[2], f"historical {row['case']} centered R2", 3e-6)
  return data


def check_fitted(path):
  data = check_native_file(path, FITTED_FIELDS, OBS * len(FIT_CASES))
  for case in FIT_CASES:
    subset = [row for row in data if row["case"] == case]
    if len(subset) != OBS or [int(row["source_row"]) for row in subset] != list(range(1, OBS + 1)):
      raise ValueError(f"{case}: fitted row keys changed")
  return data


def check_diagnostics(path):
  data = check_native_file(path, DIAGNOSTIC_FIELDS, 4)
  if [row["metric"] for row in data] != ["iv_z_limdep_se", "iv_zsq_limdep_se", "plugin_author_x_corr_sq", "plugin_structural_xsq_corr_sq"]:
    raise ValueError("diagnostic metric order changed")
  expected = (0.41049281e-1, 0.41049281e-1, 0.7974992361045375, 0.9303397766669117)
  for row, value in zip(data, expected, strict=True):
    close(row["value"], value, f"historical {row['metric']}", 3e-6)
  return data


def compare_reference(native, reference):
  specifications = (("source.csv", SOURCE_FIELDS), ("fits.csv", FIT_FIELDS), ("fitted.csv", FITTED_FIELDS), ("diagnostics.csv", DIAGNOSTIC_FIELDS))
  for name, fields in specifications:
    actual, expected = schema(native / name, fields), schema(reference / name, fields)
    if len(actual) != len(expected):
      raise ValueError(f"{name}: R row count differs")
    for index, (left, right) in enumerate(zip(actual, expected, strict=True), 1):
      for field in fields:
        if field in FIT_STRINGS or field == "metric":
          if left[field] != right[field]:
            raise ValueError(f"{name} row {index} {field} differs")
        elif field in ("source_row", "n", "df"):
          if int(left[field]) != int(right[field]):
            raise ValueError(f"{name} row {index} {field} differs")
        elif field == "p":
          close_relative(left[field], right[field], f"{name} row {index} {field}")
        else:
          close(left[field], right[field], f"{name} row {index} {field}", 1e-11)


def check_author_logs(limdep, stata, fits):
  if not re.search(r"BNL2SLS\s+\.9692581679\s+\.41049281E-01", limdep, re.IGNORECASE):
    raise ValueError("LIMDEP BNL2SLS display changed")
  if not re.search(r"XHATSQ\s+1\.642465784\s+\.17199807", limdep):
    raise ValueError("LIMDEP XHATSQ display changed")
  if not re.search(r"XSQHAT\s+\.9692581679\s+\.10150015", limdep):
    raise ValueError("LIMDEP XSQHAT display changed")
  if not re.search(r"R-squared\s*=\s+\.835618", limdep):
    raise ValueError("LIMDEP centered R-squared display changed")
  for pattern in (r"xsq\s*\|\s*1\.189495\s+\.0250721", r"xhatsq\s*\|\s*1\.642\d*\s+\.17\d+", r"xsqhat\s*\|\s*\.969\d*\s+\.10\d+"):
    if not re.search(pattern, stata, re.IGNORECASE):
      raise ValueError(f"Stata display missing: {pattern}")
  # Confirm the precise published displays against the corresponding native rows.
  for row in fits:
    if row["case"] == "plugin_squared_fit":
      close(row["beta"], 1.642465784, "XHATSQ archive", 3e-6)
    if row["case"] == "projected_xsq":
      close(row["beta"], .9692581679, "XSQHAT archive", 3e-6)


def controls(binary, author, root, source):
  occupied = root / "occupied"
  occupied.mkdir()
  sentinel = occupied / "sentinel.txt"
  sentinel.write_text("preserve\n")
  result = subprocess.run([str(binary), str(author / "mma06p1nl2sls.asc"), str(occupied)], capture_output=True, text=True)
  if result.returncode == 0 or "already exists" not in result.stdout + result.stderr or sentinel.read_text() != "preserve\n" or any((occupied / name).exists() for name in ARTIFACTS):
    raise ValueError("occupied output was not preserved")
  malformed = root / "malformed.asc"
  malformed.write_text("1 2 3\nnot numeric\n")
  invalid = root / "invalid"
  result = subprocess.run([str(binary), str(malformed), str(invalid)], capture_output=True, text=True)
  if result.returncode == 0 or invalid.exists():
    raise ValueError("malformed source published output")
  zero_z = root / "zero_z.asc"
  zero_z.write_text("".join(f"{row[0]:.17g} {row[1]:.17g} {row[2]:.17g} 0 0 {row[5]:.17g} {row[6]:.17g}\n" for row in source))
  rank_failure = root / "rank_failure"
  result = subprocess.run([str(binary), str(zero_z), str(rank_failure)], capture_output=True, text=True)
  if result.returncode == 0 or rank_failure.exists():
    raise ValueError("rank-deficient zero-z input published output")


def replay(binary, author, root):
  first, second = root / "replay_a", root / "replay_b"
  for output in (first, second):
    result = subprocess.run([str(binary), str(author / "mma06p1nl2sls.asc"), str(output)], capture_output=True, text=True)
    if result.returncode != 0:
      raise ValueError(f"replay failed: {result.stderr}")
  for name in ARTIFACTS:
    if (first / name).read_bytes() != (second / name).read_bytes():
      raise ValueError(f"replay {name} is not byte-identical")


def main():
  parser = argparse.ArgumentParser(description=__doc__)
  parser.add_argument("binary", type=Path)
  parser.add_argument("author_directory", type=Path)
  parser.add_argument("fresh_output_directory", type=Path)
  args = parser.parse_args()
  binary = args.binary.resolve()
  author = args.author_directory.resolve()
  output = args.fresh_output_directory.resolve()
  if output.exists():
    raise ValueError(f"fresh output exists: {output}")
  source, limdep, stata = source_audit(author)
  result = subprocess.run([str(binary), str(author / "mma06p1nl2sls.asc"), str(output)], capture_output=True, text=True)
  if result.returncode != 0:
    raise RuntimeError(result.stderr or result.stdout)
  check_source(output / "source.csv", source)
  fits = check_fits(output / "fits.csv")
  check_fitted(output / "fitted.csv")
  check_diagnostics(output / "diagnostics.csv")
  reference = output / "reference"
  subprocess.run(["Rscript", str(HERE / "reference.R"), str(author / "mma06p1nl2sls.asc"), str(reference)], check=True)
  compare_reference(output, reference)
  check_author_logs(limdep, stata, fits)
  controls(binary, author, output, source)
  replay(binary, author, output)
  print("PASS: 200 exact source rows, eight fit keys and finite numerics, fitted provenance, diagnostics, independent R comparison, author display checks, replay and rank/failure guards")


if __name__ == "__main__":
  main()
