"""Compare slope-only ratios to the four independent R references and source log."""
from decimal import Decimal
import hashlib
import json
import math
from pathlib import Path
import re
import sys

from check_reference import close, rows

models = ["exponential", "weibull", "gompertz", "cox"]
fields = ["value", "standard_error", "statistic", "p_value", "confidence_lower", "confidence_upper"]


def printed(directory, predictors):
  for filename, sha in {
      "mma17p4duration.do": "d8a395acb36d44d59308b3af510766a42b1f912ad0d52147abb1ef1b9a421e46",
      "mma17p4duration.txt": "740148da116e657c71d8eb378eecfaf6b557f2e1b12376f49a7d3e8222934141",
      "ema1996.dta": "98ba2e5e033b4d2423a5fe1c8c0218e3aaf1898c63c4ab5a89910edda5427a29",
  }.items():
    assert hashlib.sha256((directory/filename).read_bytes()).hexdigest() == sha, filename
  log = (directory/"mma17p4duration.txt").read_text().split("HAZARD RATIOS (Table 17.9", 1)[1]
  tables = log.split("Haz. Ratio")[1:]
  assert len(tables) == 4
  mapping = dict(RR="reprate", DR="disrate", UI="ui", RRUI="rr_ui", DRUI="dr_ui", LOGWAGE="logwage")
  for table in tables:
    block = {}
    for line in table.splitlines()[2:]:
      name, sep, data = line.partition("|")
      if not sep:
        break
      name = mapping.get(name.strip(), name.strip())
      assert name not in block and len(data.split()) == 6
      block[name] = data.split()
    assert list(block) == predictors
    yield block


def check(data, directory, fixture):
  log = [json.loads(line) for line in data.read_text().splitlines()]
  assert all(e.get("error") is None for e in log)
  fits = [e["data"] for e in log if e["result_type"] in [m.title()+"Result" for m in models]]
  assert [r["estimator"] for r in fits] == ["streg_exponential", "streg_weibull", "streg_gompertz", "stcox_breslow"]
  n, d = (400, 120) if fixture else (3343, 1073)
  predictors = fits[0]["predictors"]
  assert len(predictors) == 40
  source = [None]*4 if fixture else list(printed(directory, predictors))
  largest = 0.
  checks = 0
  for model, fit, table in zip(models, fits, source, strict=True):
    ref = directory/model
    if model == "exponential" and fixture:
      ref = directory/"duration_exponential/reference"
    gates = rows(ref/("reference.csv" if model == "exponential" else "robust.csv"))
    values = {r["path"]: float(r["value"]) for r in gates}
    names = (ref/"parameter_names.txt").read_text().splitlines()
    offset = int(model != "cox")
    assert names[offset:offset+40] == fit["predictors"] == predictors
    assert fit["robust"] and fit["observation_count"] == n and fit["failure_count"] == d
    assert fit["sample"]["retained_indices"] == list(range(n))
    assert fit["hazard_ratio_scale"] == "one_unit_at_fixed_other_predictors"
    assert [r["name"] for r in fit["hazard_ratios"]] == predictors
    assert [r["name"] for r in fit["coefficients"]] == names[:40+offset]
    for i, row in enumerate(fit["hazard_ratios"], offset):
      b, se, z, p, lo, hi = [values[f"/coefficients/{i}/{f}"] for f in fields]
      expected = [math.exp(b), math.exp(b)*se, z, p, math.exp(lo), math.exp(hi)]
      for j, field in enumerate(fields):
        x, y = row[field], expected[j]
        close(x, y, field != "statistic")
        largest = max(largest, abs(x-y)/(1+abs(y)))
        if table is not None:
          cell = table[row["name"]][j]
          unit = 10.**Decimal(cell).as_tuple().exponent
          assert abs(x-float(cell)) <= .500000001*unit, (model, row["name"], field, x, cell)
        checks += 1
    ui = fit["hazard_ratios"][2]
    assert ui["name"] == "ui"
    print(model, "UI at RR=DR=0", ui["value"], ui["confidence_lower"], ui["confidence_upper"])
  assert checks == 960
  print(checks, "R comparisons,", 0 if fixture else checks, "published log cells. Max scaled R error", largest)


if __name__ == "__main__":
  assert len(sys.argv) in (3, 4)
  if len(sys.argv) == 4:
    assert sys.argv[3] == "--fixture"
  check(Path(sys.argv[1]), Path(sys.argv[2]), len(sys.argv) == 4)
