#!/usr/bin/env python3
"""Audit the complete grid of settings in the Table 13.3 companion source."""

import argparse
import csv
from pathlib import Path
import subprocess

import verify_sur as sur


SIZES = (1000, 10000)
DRAWS = (50000, 100000)
VARIANCES = (10, 1, 0.1)


def prepare(author, output):
  # Pin the author's source and its fixed-seed listing before generating data.
  sur.historical_summary(author)
  output.mkdir()
  for n in SIZES:
    case = output / str(n)
    case.mkdir()
    sur.write_observations(case / "rows.csv", n)
    for draws in DRAWS:
      innovations = case / f"innovations-{draws}.csv"
      sur.write_innovations(innovations, n, draws)
      for tau in VARIANCES:
        trial = case / f"{draws}-{tau}"
        trial.mkdir()
        sur.write_run(trial / "settings.csv", n, draws, tau)
        print(f"R reference N={n}, retained={draws}, tau={tau}", flush=True)
        subprocess.run(["Rscript", sur.HERE / "reference.R", case / "rows.csv", innovations,
                        trial / "settings.csv", trial / "reference"], check=True)


def audit(binary, output):
  results = []
  for n in SIZES:
    case = output / str(n)
    observations = [tuple(map(float, row.values())) for row in sur.rows(case / "rows.csv")]
    for draws in DRAWS:
      for tau in VARIANCES:
        trial = case / f"{draws}-{tau}"
        native, ref = trial / "native", trial / "reference"
        subprocess.run([binary, native, str(n), str(sur.BURN), str(draws), str(tau),
                        str(sur.SEED)], check=True)
        sur.check_observations(native, observations, n)
        sur.check_run(native, n, draws, tau)
        sur.check_draws(native, ref, draws)
        samples = sur.rows(native / "draws.csv")
        sur.check_summary(native, ref, samples, draws)
        sur.check_acf(native, ref, samples)
        # Longer runs continue the same chain, including the burn-in.
        if draws == DRAWS[1]:
          shorter = case / f"{DRAWS[0]}-{tau}" / "native" / "draws.csv"
          if not (native / "draws.csv").read_bytes().startswith(shorter.read_bytes()):
            raise ValueError("longer chain does not preserve the draw prefix")
        for row in sur.rows(native / "summary.csv"):
          results.append(dict(n=n, retained=draws, tau=tau, **row))
        del samples
  sur.controls(binary, output)
  if len(results) != 168:
    raise ValueError("incomplete SUR sensitivity report")
  with (output / "sensitivity.csv").open("x", newline="") as stream:
    writer = csv.DictWriter(stream, fieldnames=results[0].keys(), lineterminator="\n")
    writer.writeheader()
    writer.writerows(results)
  print("PASS 12 settings, 900000 draws, 168 summaries, 1680 autocorrelations, 6 prefix checks")


def main():
  parser = argparse.ArgumentParser(description=__doc__)
  parser.add_argument("binary", type=Path)
  parser.add_argument("author_directory", type=Path)
  parser.add_argument("fresh_output_directory", type=Path)
  args = parser.parse_args()
  output = args.fresh_output_directory.resolve()
  prepare(args.author_directory.resolve(), output)
  audit(args.binary.resolve(), output)


if __name__ == "__main__":
  main()
