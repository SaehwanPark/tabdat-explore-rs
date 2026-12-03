"""Compare the fishing-mode Hausman–McFadden tests with independent R."""
import csv
import json
import math
from pathlib import Path
import subprocess
import sys


binary = Path(sys.argv[1]).resolve()
work = Path(sys.argv[2]).resolve()
with (work / "R_iia.csv").open(newline="") as stream:
  reference = list(csv.DictReader(stream))
assert [int(case["excluded"]) for case in reference] == [1, 2, 3, 4]
assert [case["valid"] for case in reference] == ["TRUE", "TRUE", "FALSE", "FALSE"]

for case in reference:
  code = int(case["excluded"])
  run = subprocess.run(
    [binary, "--json", "-c", "use Nldata.csv", "-c", "isid source_row",
     "-c", "generate ydiv1000 = income/1000", "-c", "mlogit mode ydiv1000, baseoutcome(1)",
     "-c", f"estat iia, exclude({code})"],
    cwd=work, text=True, capture_output=True,
  )
  results = [json.loads(line) for line in run.stdout.splitlines()]
  assert all(record["schema_version"] == 1 for record in results)
  reports = [record["data"] for record in results if record.get("result_type") == "MultinomialIiaTestResult"]
  if case["valid"] == "FALSE":
    assert run.returncode != 0 and not reports
    assert float(case["smallest_eigenvalue"]) < 0
    assert "reduced minus full covariance is not safely positive definite" in run.stdout + run.stderr
    print(f"exclude({code}): unavailable with an indefinite covariance difference")
    continue

  assert run.returncode == 0 and not run.stderr, run.stderr
  report, = reports
  assert report["estimator"] == "mlogit" and report["test"] == "hausman_mcfadden"
  assert report["sample"] == "retained_estimation_design"
  assert report["reference_distribution"] == "asymptotic_chi_square"
  assert report["excluded_category"] == code and report["full_count"] == 1182
  assert report["reduced_count"] == int(case["reduced_n"]) and report["base_outcome"] == int(case["base_outcome"])
  kept = [category for category in range(1, 5) if category != code]
  assert report["reduced_categories"] == kept
  assert report["parameter_names"] == [
    f"{category}:{term}" for category in kept if category != report["base_outcome"]
    for term in ("intercept", "ydiv1000")
  ]
  assert report["degrees_of_freedom"] == int(case["df"]) == 4
  assert report["minimum_scaled_pivot"] > 128 * sys.float_info.epsilon
  for name, tolerance in [("statistic", 1e-6), ("p_value", 1e-7)]:
    assert math.isclose(report[name], float(case[name]), rel_tol=0, abs_tol=tolerance)
  for full, reduced, difference in zip(report["full_covariance"], report["reduced_covariance"],
                                       report["covariance_difference"], strict=True):
    for a, b, delta in zip(full, reduced, difference, strict=True):
      assert math.isclose(b - a, delta, rel_tol=0, abs_tol=1e-14)
  error = abs(report["statistic"] - float(case["statistic"]))
  print(f"exclude({code}): chi-square(4) {report['statistic']:.8f}, p {report['p_value']:.8f}, R error {error:.2e}")
