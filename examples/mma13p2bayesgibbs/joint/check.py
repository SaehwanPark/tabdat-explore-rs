#!/usr/bin/env python3
"""Audit the Table 13.3 system in a fresh directory with its generated CSV."""

import argparse
import csv
import json
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory
import xml.etree.ElementTree as ET

from arviz_stats.base import array_stats
import duckdb
import numpy as np
from scipy.stats import rankdata

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
import verify_diagnostics
import verify_sur as reference

NAMES = ["y1__intercept", "y1__x1", "y2__intercept", "y2__x2",
         "sigma11", "sigma12", "sigma22"]
N = 50_000
SEED = 10101
STEP = 0xD2B74407B1CE6E93


def compare(actual, expected, tolerance=2e-11):
  left, right = np.asarray(actual), np.asarray(expected)
  assert left.shape == right.shape, (left.shape, right.shape)
  delta = np.abs(left - right) / (1 + np.abs(right))
  assert np.max(delta) <= tolerance, np.max(delta)
  return np.max(delta)


def replay(directory, retained=N, burn=5000, seed=SEED):
  with TemporaryDirectory() as temp:
    work = Path(temp)
    expected = reference.write_observations(work / "expected.csv")
    reference.check_observations(directory, expected)
    reference.write_innovations(work / "innovations.csv", retained=retained, burn=burn, seed=seed)
    reference.write_run(work / "run.csv", retained=retained, burn=burn, seed=seed)
    subprocess.run([
      "Rscript", HERE.parent / "reference.R", directory / "observations.csv",
      work / "innovations.csv", work / "run.csv", work / "reference",
    ], check=True)
    draws = np.loadtxt(work / "reference/draws.csv", skiprows=1, delimiter=",")
    np.testing.assert_array_equal(draws[:, 0], np.arange(1, retained + 1))
    assert draws.shape == (retained, 8)
    return draws[:, 1:]


def summarize(draws, estimate, diagnostics, trace=None):
  expected = [draws.mean(), draws.std(ddof=1), *np.quantile(draws, [.025, .975])]
  actual = [estimate[k] for k in ("mean", "sd", "ci_lower", "ci_upper")]
  compare(actual, expected)
  series = np.atleast_2d(draws)
  if len(series) == 1:
    assert diagnostics["r_hat"] is None
  else:
    # Folded ranks are discontinuous at ties. Two observations bracketing
    # the median can tie in one QR calculation but differ by one ulp in
    # the other. Always evaluate R-hat on the exact, separately checked
    # stored values and audit any rank disagreement with the R replay.
    assert trace is not None
    target = array_stats.rhat(trace)
    assert np.isclose(diagnostics["r_hat"], target, rtol=1e-8, atol=0.)
    np.testing.assert_array_equal(rankdata(trace), rankdata(series))
    x = rankdata(np.abs(trace - np.median(trace)))
    y = rankdata(np.abs(series - np.median(series)))
    changed = x != y
    if changed.any():
      assert changed.sum() == 2 and x[changed].max() <= 2 and y[changed].max() <= 2
      print(f"{estimate.get('name', 'contrast')}: central folded ranks {x[changed]} "
            f"vs {y[changed]}, R-hat shift {target-array_stats.rhat(series):.3g}")
    else:
      assert np.isclose(diagnostics["r_hat"], array_stats.rhat(series), rtol=1e-8, atol=0.)
  assert diagnostics["mcse_mean"] == estimate["mcse"]
  for field, target in [
    ("ess_bulk", array_stats.ess(series)),
    ("ess_tail", array_stats.ess(series, method="tail", prob=(.05, .95))),
    ("mcse_mean", array_stats.mcse(series)),
    ("mcse_sd", array_stats.mcse(series, method="sd")),
  ]:
    assert np.isclose(diagnostics[field], target, rtol=1e-8, atol=0.), (field, diagnostics[field], target)


def check_fit(events, draws):
  kinds = ["LoadResult", "BayesMcmcResult", "TableResult", "BayesLincomResult",
           "BayesPlotResult", "BayesPlotResult", "KeepResult", "DropResult"]
  kinds += ["PredictionResult"] * 4 + ["PosteriorDrawsSavedResult"] * 2 + ["ExportResult"]
  assert [e["result_type"] for e in events] == kinds
  assert all(e["schema_version"] == 1 and "error" not in e for e in events)
  fit, table, contrast = [e["data"] for e in events[1:4]]
  assert fit["sample"] == {"total_observations": 1000, "dropped_observations": 0}
  assert fit["equations"] == [{"outcome": f"y{i}", "predictors": [f"x{i}"]} for i in (1, 2)]
  assert fit["precision_prior"] == {"family": "wishart", "scale": [[1, 0], [0, 1]], "df": 5}
  assert fit["coefficient_prior_variance"] == 10
  assert fit["command_name"] == "sureg" and fit["sampler"] == "normal_wishart_gibbs"
  assert fit["ci_level"] == .95 and fit["interval_method"] == "equal_tail"
  assert [fit[k] for k in ("observation_count", "seed", "chains", "burnin", "draws", "thin")] == [
    1000, SEED, 1, 5000, N, 1,
  ]
  assert [e["name"] for e in fit["estimates"]] == NAMES
  assert len(table["rows"]) == 36 and table["rows"][-1] == ["sampler", "divergence_count", None]
  for j, (estimate, diagnostics) in enumerate(zip(fit["estimates"], fit["diagnostics"], strict=True)):
    summarize(draws[:, j], estimate, diagnostics)
    for k, field in enumerate(["ess_bulk", "ess_tail", "r_hat", "mcse_mean", "mcse_sd"]):
      assert table["rows"][j * 5 + k] == [NAMES[j], field, diagnostics[field]]
  slope_difference = draws[:, 1] - draws[:, 3]
  summarize(slope_difference, contrast, contrast["diagnostics"])
  assert contrast["probability_positive"] == (slope_difference > 0).mean()
  assert "p_value" not in contrast
  print("7 parameters and 1 contrast, 32 location/scale/interval fields and 32 ArviZ diagnostics")


def check_plots(directory, draws):
  for kind in ("density", "acf"):
    tree = ET.parse(directory / f"joint_{kind}.svg")
    panels = tree.findall(".//*[@data-parameter]")
    assert [p.attrib["data-parameter"] for p in panels] == NAMES
    for series, panel in zip(draws.T, panels, strict=True):
      if kind == "density":
        counts, edges = np.histogram(series, bins=30)
        bars = panel.findall(".//*[@data-count]")
        np.testing.assert_array_equal([int(b.attrib["data-count"]) for b in bars], counts)
        compare([float(b.attrib["data-lower"]) for b in bars], edges[:-1])
        compare([float(b.attrib["data-upper"]) for b in bars], edges[1:])
      else:
        line, = panel.findall(".//*[@data-values]")
        z = series - series.mean()
        expected = [z[:N-lag] @ z[lag:] / (z @ z) for lag in range(31)]
        compare(np.fromstring(line.attrib["data-values"], sep=","), expected)
  print("210 posterior bin counts and boundaries, 217 autocorrelations")


def check_predictions(directory, events, draws):
  with (directory / "joint_predictions.csv").open(newline="") as stream:
    reports = list(csv.DictReader(stream))
  assert len(reports) == 10
  rows = np.loadtxt(directory / "observations.csv", skiprows=1, delimiter=",", max_rows=10)
  covariance = draws[:, [4, 5, 5, 6]].reshape(-1, 2, 2)
  factor = np.linalg.cholesky(covariance)
  innovations = np.empty((N, 10, 2))
  for i in range(10):
    stream = reference.GaussianVariates(SEED + (8 + i) * STEP)
    innovations[:, i] = np.fromiter((stream.normal() for _ in range(2*N)), float).reshape(N, 2)
  means = draws[:, None, [0, 2]] + draws[:, None, [1, 3]] * rows[None, :, 1:3]
  predicted = means + np.einsum("nij,nkj->nki", factor, innovations)
  errors = []
  with duckdb.connect() as db:
    for j, name in enumerate(("first", "second")):
      saved = events[12+j]["data"]
      assert saved["complete_observations"] == 10 and saved["row_count"] == N*10
      data = db.execute("select * from read_parquet(?)", [str(directory / f"{name}.parquet")]).fetchnumpy()
      assert list(data) == ["observation_index", "chain", "draw", "value"]
      np.testing.assert_array_equal(data["chain"], np.zeros(N*10))
      np.testing.assert_array_equal(data["draw"], np.repeat(np.arange(N), 10))
      np.testing.assert_array_equal(data["observation_index"], np.tile(np.arange(10), N))
      errors.append(compare(data["value"].reshape(N, 10), predicted[:, :, j]))
      for label, source in [("mean", means), ("response", predicted)]:
        column = f"{label}{j+1}"
        for i, report in enumerate(reports):
          assert int(report["row"]) == i+1
          vector = source[:, i, j]
          for suffix, target in [("", vector.mean()), ("_lower", np.quantile(vector, .05)),
                                 ("_upper", np.quantile(vector, .95))]:
            errors.append(compare(float(report[column + suffix]), target))
          if label == "response":
            errors.append(compare(float(report[column + "_std"]), vector.std()))
  print(f"1,000,000 paired predictive values and 140 summaries, max scaled error {max(errors):.3g}")



def check_chains(directory, draws):
  with (directory / "chains.jsonl").open() as stream:
    events = [json.loads(line) for line in stream]
  kinds = ["LoadResult", "BayesMcmcResult", "TableResult", "BayesLincomResult",
           "BayesPlotResult", "DropResult", "PredictionResult", "PredictionResult", "ExportResult"]
  assert [e["result_type"] for e in events] == kinds
  fit, table, contrast = [e["data"] for e in events[1:4]]
  assert [fit[k] for k in ("observation_count", "seed", "chains", "burnin", "draws", "thin")] == [
    1000, SEED, 4, 1000, 2000, 1,
  ]
  panels = verify_diagnostics.panels(directory, events[4], fit)
  assert len(panels) == 7 and len(table["rows"]) == 36
  errors = []
  traces = []
  for j, panel in enumerate(panels):
    matrix = draws[:, :, j]
    points = verify_diagnostics.lines(panel, 4, 2000)
    errors.append(compare(points, matrix))
    traces.append(np.asarray(points))
    summarize(matrix, fit["estimates"][j], fit["diagnostics"][j], traces[-1])
  slope_difference = draws[:, :, 1] - draws[:, :, 3]
  summarize(slope_difference, contrast, contrast["diagnostics"], traces[1] - traces[3])
  assert contrast["probability_positive"] == (slope_difference > 0).mean()
  rows = np.loadtxt(directory / "observations.csv", skiprows=1, delimiter=",")
  forecasts = np.genfromtxt(directory / "joint_means.csv", names=True, delimiter=",")
  np.testing.assert_array_equal(forecasts["row"], np.arange(1, 1001))
  for j, key in enumerate(("fit1", "fit2")):
    x = rows[:, j + 1]
    a, b = draws[:, :, 2*j:2*j+2].reshape(-1, 2).T
    for start in range(0, len(x), 100):
      block = slice(start, start+100)
      mean = a[:, None] + b[:, None] * x[block]
      limits = np.quantile(mean, [.025, .975], axis=0)
      errors.append(compare(forecasts[key][block], mean.mean(axis=0)))
      errors.append(compare(forecasts[key + "_lower"][block], limits[0]))
      errors.append(compare(forecasts[key + "_upper"][block], limits[1]))
  print(f"4 chains, 56,000 trace values and coordinates, 6,000 fitted mean fields, "
        f"40 ArviZ diagnostics, max scaled error {max(errors):.3g}")


def main():
  parser = argparse.ArgumentParser(description=__doc__)
  parser.add_argument("directories", nargs="+", type=Path, help="output directories with observations.csv and result.jsonl")
  options = parser.parse_args()
  draws = replay(options.directories[0].resolve())
  chains = np.stack([
    replay(options.directories[0].resolve(), 2000, 1000, (SEED + chain * STEP) & reference.MASK)
    for chain in range(4)
  ])
  for directory in options.directories:
    assert (directory / "observations.csv").read_bytes() == (options.directories[0] / "observations.csv").read_bytes()
    with (directory / "result.jsonl").open() as stream:
      events = [json.loads(line) for line in stream]
    check_fit(events, draws)
    check_plots(directory, draws)
    check_predictions(directory, events, draws)
    check_chains(directory, chains)


if __name__ == "__main__":
  if not __debug__:
    raise RuntimeError("Run without -O to enable numerical checks")
  main()
