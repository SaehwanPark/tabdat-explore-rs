"""Audit stratified Cox membership, inference, PH diagnostics and current predictions."""
import csv
import json
import math
from pathlib import Path
import sys


def rows(path):
  with open(path, newline="") as f:
    return list(csv.DictReader(f))


def audit(source, log, output, reference):
  def ref(name):
    return rows(Path(reference) / f"{name}.csv")

  errors, tails = [], []

  def check(value, expected, tail=False):
    y = float(expected)
    assert math.isfinite(value) and math.isfinite(y)
    errors.append(abs(value-y)/(1+abs(y)))
    assert errors[-1] < 1e-8, (value, y)
    if tail:
      assert 0 <= value <= 1
      tails.append(abs(value-y)/max(1e-300, y))
      assert tails[-1] < 1e-7, (value, y, tails[-1])

  data = rows(source)
  n = len(data)
  event_count, k, knot_count = {3343: (1073, 39, 45), 400: (120, 39, 50), 172: (75, 3, 64)}[n]
  key = "transplant" if n == 172 else "ui"
  second = "cluster" if n == 172 else "robust"
  events = [json.loads(line) for line in Path(log).read_text().splitlines()]
  assert all(e.get("error") is None for e in events)

  def results(name):
    return [e["data"] for e in events if e["result_type"] == name]

  model, sandwich = results("CoxResult")
  for method, fit in (("model", model), (second, sandwich)):
    summary, = ref(method+"_summary")
    expected = ref(method)
    assert fit["predictors"] == [row["term"] for row in expected]
    assert len(expected) == k and key not in fit["predictors"]
    assert fit["observation_count"] == n and fit["failure_count"] == event_count
    assert fit["sample"]["retained_indices"] == list(range(n))
    assert fit["ties"] == "breslow" and fit["robust"] == (method != "model")
    assert fit["strata"]["variable"] == key and fit["strata"]["key_type"]
    assert not ({"baseline", "kp_baseline", "baseline_reference_values", "ph_diagnostics"} & fit.keys())
    assert fit["baseline_reference"].startswith("within_stratum")
    units = int(summary["G"])
    if method == "cluster":
      assert fit["cluster_count"] == units == 103
      assert fit["sample"]["cluster_groups"] == [r["id"] for r in data]
    check(fit["covariance_correction"], 1 if method == "model" else units/(units-1))
    check(fit["null_log_likelihood"], summary["null"])
    check(fit["log_likelihood"], summary["ll"])
    check(fit["likelihood_ratio"], summary["lr"])
    assert fit["likelihood_ratio_df"] == fit["omnibus_wald"]["degrees_of_freedom"] == k
    if method == "model":
      check(fit["likelihood_ratio_p_value"], summary["lrp"], True)
    else:
      assert fit["likelihood_ratio_p_value"] is None
    check(fit["omnibus_wald"]["statistic"], summary["wald"])
    check(fit["omnibus_wald"]["p_value"], summary["wp"], True)
    for i, (r, c, cov) in enumerate(zip(expected, fit["coefficients"], fit["covariance_matrix"], strict=True)):
      assert c["name"] == r["term"] and len(cov) == k
      for name, field in (("value", "b"), ("standard_error", "se"), ("statistic", "z"),
                          ("p_value", "p"), ("confidence_lower", "lo"), ("confidence_upper", "hi")):
        check(c[name], r[field], field == "p")
      for j, v in enumerate(cov):
        check(v, r[f"X{j+1}"])
      if method != "model":
        ratio = fit["hazard_ratios"][i]
        assert fit["hazard_ratio_scale"].startswith("one_unit_within_stratum")
        for name, field in (("value", "b"), ("confidence_lower", "lo"), ("confidence_upper", "hi")):
          check(ratio[name], math.exp(float(r[field])))
        check(ratio["standard_error"], math.exp(float(r["b"]))*float(r["se"]))
    assert [v["key"] for v in fit["strata"]["levels"]] == ["0", "1"]
    knots = ref("knots")
    assert len(knots) == knot_count
    for level in fit["strata"]["levels"]:
      g = level["key"]
      members = [i for i, r in enumerate(data) if int(float(r[key])) == int(g)]
      assert level["retained_indices"] == members and level["observation_count"] == len(members)
      means = [r for r in ref("means") if r["g"] == g]
      assert [r["term"] for r in means] == fit["predictors"]
      for mean, r in zip(level["baseline_reference_values"], means, strict=True):
        check(mean, r["mean"])
      local = [r for r in knots if r["g"] == g]
      assert level["failure_count"] == sum(int(r["D"]) for r in local)
      for knot, kp, r in zip(level["baseline"], level["kp_baseline"], local, strict=True):
        assert knot["time"] == kp["time"] == float(r["t"])
        assert knot["risk_count"] == int(r["Y"]) and knot["event_count"] == int(r["D"])
        for name, field in (("increment", "delta"), ("cumulative_hazard", "base"), ("survival", "S")):
          check(knot[name], r[field])
        check(kp["survival"], r["kp"])
  ph = ref("ph")
  assert len(ph) == 4*(k+1)
  for report, scale in zip(results("CoxPhTestResult"), ("identity", "log", "rank", "km"), strict=True):
    assert report["time_scale"] == scale and report["degrees_of_freedom"] == k
    assert report["distinct_failure_times"] == len({r["t"] for r in knots})
    for term in report["terms"]+[report]:
      r = ph.pop(0)
      assert (scale, term.get("name", "GLOBAL")) == (r["method"], r["term"])
      check(term["statistic"], r["chi"])
      check(term["p_value"], r["p"], True)
  assert not ph
  if key == "ui":
    b = ref("robust")
    for i, result in enumerate(results("HazardContrastResult")):
      assert i < 2
      idx = (0, 2) if i else (0,)
      beta = .1*sum(float(b[j]["b"]) for j in idx)
      se = .1*math.sqrt(sum(float(b[j][f"X{l+1}"]) for j in idx for l in idx))
      h = result["hazard_ratio"]
      check(h["value"], math.exp(beta))
      check(h["standard_error"], se*math.exp(beta))
      check(h["confidence_lower"], math.exp(beta-1.959963984540054*se))
      check(h["confidence_upper"], math.exp(beta+1.959963984540054*se))
    assert len(results("HazardContrastResult")) == 2
    joint, = results("TestResult")
    a, c, d = (float(b[i][j]) for i, j in ((2, "X3"), (2, "X4"), (3, "X4")))
    x, y = float(b[2]["b"]), float(b[3]["b"])
    wald = (x*x*d - 2*x*y*c + y*y*a)/(a*d-c*c)
    assert joint["df"] == 2
    check(joint["statistic"], wald)
    check(joint["p_value"], math.exp(-wald/2), True)
  for i, (raw, native, point) in enumerate(zip(data, rows(output), ref("points"), strict=True)):
    assert int(point["row"]) == i+1 and float(raw[key]) == float(point["g"])
    for name, value in raw.items():
      assert math.isclose(float(native[name]), float(value), rel_tol=1e-14, abs_tol=1e-15)
    if key == "ui":
      for name, rate in (("rr_ui", "reprate"), ("dr_ui", "disrate")):
        check(float(native[name]), float(raw[rate])*float(raw["ui"]))
    for name in ("xb", "H", "S", "kp", "jump", "martingale"):
      check(float(native[name]), point[name])
  print(n, "rows", knot_count, "stratum knots", len(errors), "values checked")
  print("Maximum scaled error", max(errors), "relative tail error", max(tails))


if __name__ == "__main__":
  audit(*sys.argv[1:])
