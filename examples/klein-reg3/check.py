"""Check ordered structural estimates, inference and every current-row score."""
import csv
import hashlib
import json
import math
from pathlib import Path


def rows(path):
  with open(path, newline="", encoding="utf-8") as stream:
    return list(csv.DictReader(stream))


def printed(key, model):
  # Stata reg3, examples 1 and 3. Preserve printed decimals, including trailing zeros.
  reference = {
    "klein": [
      "22 2 1.776297 0.9388 208.02 0.0000",
      "22 3 2.372443 0.8542 80.04 0.0000",
      ".8012754 .1279329 6.26 0.000 .5505314 1.052019",
      "1.029531 .3048424 3.38 0.001 .432051 1.627011",
      "19.3559 3.583772 5.40 0.000 12.33184 26.37996",
      ".4026076 .2567312 1.57 0.117 -.1005764 .9057916",
      "1.177792 .5421253 2.17 0.030 .1152461 2.240338",
      "-.0281145 .0572111 -0.49 0.623 -.1402462 .0840173",
      "14.63026 10.26693 1.42 0.154 -5.492552 34.75306",
    ],
    "system": [
      "21 3 .9443305 0.9801 864.59 0.0000",
      "21 3 1.446736 0.8258 162.98 0.0000",
      "21 3 .7211282 0.9863 1594.75 0.0000",
      ".1248904 .1081291 1.16 0.248 -.0870387 .3368194",
      ".1631439 .1004382 1.62 0.104 -.0337113 .3599992",
      ".790081 .0379379 20.83 0.000 .715724 .8644379",
      "16.44079 1.304549 12.60 0.000 13.88392 18.99766",
      "-.0130791 .1618962 -0.08 0.936 -.3303898 .3042316",
      ".7557238 .1529331 4.94 0.000 .4559805 1.055467",
      "-.1948482 .0325307 -5.99 0.000 -.2586072 -.1310893",
      "28.17785 6.793768 4.15 0.000 14.86231 41.49339",
      ".4004919 .0318134 12.59 0.000 .3381388 .462845",
      ".181291 .0341588 5.31 0.000 .1143411 .2482409",
      ".149674 .0279352 5.36 0.000 .094922 .2044261",
      "1.797216 1.115854 1.61 0.107 -.3898181 3.984251",
    ],
  }
  actual = []
  estimates = []
  for eq in model["equations"]:
    actual.append([model["observation_count"], eq["df"], eq["rmse"], eq["r_squared"],
                   eq["chi2"], eq["p_value"]])
    base = eq["parameter_start"]
    for j in [*range(base + 1, base + eq["df"] + 1), base]:
      c = model["coefficients"][j]
      estimates.append([c["value"], c["standard_error"], c["statistic"], c["p_value"],
                        model["lower"][j], model["upper"][j]])
  for row, line in zip(actual + estimates, reference[key], strict=True):
    for x, target in zip(row, line.split(), strict=True):
      half = 0.5 * 10**-len(target.partition(".")[2]) if "." in target else 0.
      assert abs(x - float(target)) <= half, (key, x, target)
  print(key, 6 * len(reference[key]), "fields agree at published precision")


def check(key):
  small = key == "klein"
  iteration = key == "iterated"
  equations = (["consump wagepriv wagegovt", "wagepriv consump govt capital1"] if small
               else ["consump profits profits1 wagetot", "invest profits profits1 capital1",
                     "wagepriv totinc totinc1 year"])
  m = len(equations)
  p = sum(len(eq.split()) for eq in equations)
  names = [eq.split()[0] for eq in equations]
  params = [eq.split()[0] + "__" + x for eq in equations
            for x in ["intercept"] + eq.split()[1:]]
  instruments = ("wagegovt govt capital1" if small
                 else "profits1 capital1 totinc1 year taxnetx wagegovt govt").split()
  n = 22 if small else 21
  log = [json.loads(line) for line in Path(key + ".json").read_text().splitlines()]
  assert len(log) == 6 + 3 * m and all("error" not in e for e in log)
  assert log[2]["result_type"] == "Reg3Result" and log[-1]["result_type"] == "ExportResult"
  d = log[2]["data"]
  assert d["parameter_names"] == params == [c["name"] for c in d["coefficients"]]
  assert d["observation_count"] == d["covariance_divisor"] == n
  assert d["sample"]["retained_indices"] == list(range(22 - n, 22))
  assert d["weak_iv_robust"] is False and d["instruments"] == instruments
  assert d["endogenous"] == names + ([] if small else ["wagetot", "profits", "totinc"])
  assert d["estimator"] == ("iterated_" if iteration else "") + "three_stage_least_squares"
  assert d["residual_source"] == ("iterated_structural" if iteration else "two_stage_structural")
  if iteration:
    it = d["iteration"]
    assert 1 <= it["iterations"] <= 100 and it["tolerance"] == 1e-12
    assert all(0 <= it[k] <= 1e-12 for k in ("max_relative_step", "max_covariance_change"))
  else:
    assert "iteration" not in d
    printed(key, d)

  count, nulls, largest, tail = 0, 0, 0., 0.

  def compare(x, ref, prob=False):
    nonlocal count, nulls, largest, tail
    count += 1
    if ref == "":
      assert x == "", (key, x, ref)
      nulls += 1
      return
    x, ref = float(x), float(ref)
    assert math.isfinite(x) and math.isfinite(ref)
    if prob:
      assert 0 <= x <= 1
      assert abs(x - ref) <= 1e-8 * abs(ref), (key, count, x, ref)
      tail = max(tail, abs(x / ref - 1) if ref else 0)
    else:
      err = abs(x - ref) / (1 + abs(ref))
      assert err <= 1e-10, (key, count, x, ref)
      largest = max(largest, err)

  def reference(name):
    return rows(f"{key}_{name}.csv")

  for i, (c, ref) in enumerate(zip(d["coefficients"], reference("coefficients"), strict=True)):
    for a, b in zip(["value", "standard_error", "statistic", "p_value"], ["b", "se", "z", "p"]):
      compare(c[a], ref[b], b == "p")
    for a, b in [("lower", "lo"), ("upper", "hi"), ("two_stage_coefficients", "initial")]:
      compare(d[a][i], ref[b])
    assert len(d["covariance_matrix"][i]) == p
    for j in range(p):
      compare(d["covariance_matrix"][i][j], ref[f"X{j+1}"])
  for matrix, tag in [("initial_residual_covariance", "initial"), ("residual_covariance", "sigma")]:
    target = reference(tag)
    assert len(target) == m
    for i, ref in enumerate(target):
      for j in range(m):
        compare(d[matrix][i][j], ref[f"V{j+1}"])
        if tag == "sigma":
          sd = math.sqrt(float(ref[f"V{i+1}"]) * float(target[j][f"V{j+1}"]))
          compare(d["residual_correlation"][i][j], float(ref[f"V{j+1}"]) / sd)

  stages = []
  for i, (eq, ref) in enumerate(zip(d["equations"], reference("equations"), strict=True)):
    assert [eq["outcome"]] + eq["predictors"] == equations[i].split()
    assert eq["parameter_start"] == params.index(names[i] + "__intercept")
    for field, name in zip(["rmse", "r_squared", "chi2", "df", "p_value"],
                           ["rmse", "r2", "chi2", "df", "p"], strict=True):
      compare(eq[field], ref[name], name == "p")
    stage = d["first_stage"][i]
    assert stage["outcome"] == names[i]
    for diag in stage["diagnostics"]:
      assert diag["observation_count"] == n
      assert diag["excluded_instruments"] == [x for x in instruments if x not in eq["predictors"]]
      stages.append((i + 1, diag))
  for (j, diag), ref in zip(stages, reference("stages"), strict=True):
    assert int(ref["eq"]) == j and diag["endogenous"] == ref["term"]
    for field, name in zip(["numerator_df", "denominator_df", "partial_r_squared",
                            "shea_partial_r_squared", "f_statistic", "p_value"],
                           ["df1", "df2", "partial", "shea", "f", "p"]):
      compare(diag[field], ref[name], name == "p")
  contrast, joint = log[3]["data"], log[4]["data"]
  assert joint["is_chi2"] and joint["df"] == m and contrast["df_residual"] is None
  ref, = reference("tests")
  for x, name in zip([n, contrast["estimate"], contrast["standard_error"], contrast["p_value"],
                      joint["statistic"], joint["p_value"]], ["n", "lc", "lcse", "lp", "joint", "jp"]):
    compare(x, ref[name], name in ("lp", "jp"))

  assert count == p * (7 + p) + 3*m*m + 5*m + 6*(2 if small else 4) + 6
  estimates = count
  native = reference("native")
  assert len(native) == 22
  for i, (record, target) in enumerate(zip(native, reference("predictions"), strict=True)):
    assert int(record["yr"]) == 1920 + i and int(target["row"]) == i + 1
    assert bool(int(target["retained"])) == (i in d["sample"]["retained_indices"])
    for column, value in target.items():
      if column not in ("row", "retained"):
        compare(record[column], value)
  assert count - estimates == 22*m*5 and nulls == (22 - n)*m*5
  print(f"{key}  {estimates} estimates and tests, {count-estimates} scores including {nulls} nulls"
        f"  max scaled error {largest:.3g}  max relative probability error {tail:.3g}")
  return count


if __name__ == "__main__":
  assert hashlib.sha256(Path("klein.dta").read_bytes()).hexdigest() == (
    "7249a09f2d9fded554fae13dcaed79202d968eab6b8c3fd8e7ae50b742f2248a")
  print(sum(check(k) for k in ("klein", "system", "iterated")), "checks passed")
