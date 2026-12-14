"""Check the four MMA patent matrices and every constituent resampling audit."""
import argparse
import csv
from decimal import Decimal
import filecmp
import hashlib
import json
import math
from pathlib import Path
import re
import subprocess
import sys
from tempfile import TemporaryDirectory

# Draw-table stem, independent reference, displayed name, groups, usable in old log.
MODELS = (
  ("pooled_poisson", "pooled", "poisbootse", 346, 500),
  ("conditional_fe", "conditional", "poisfebootse", 324, 500),
  ("gamma_re", "gamma_re", "poisrebootse", 346, 500),
  ("exchangeable_gee", "exchangeable_gee", "poispabootse", 346, 338),
)


def historical(log):
  raw = log.read_bytes()
  assert hashlib.sha256(raw).hexdigest() == "92f68c76063cf083217724f1b1b45cfaf8ae7a8c7ce0b4a1d5f62accd86dc208"
  text = raw.decode("latin1")
  assert re.findall(r"^\. matrix list (\w+)", text, re.M) == [m[2] for m in MODELS]
  # The seven listed cells must agree with the seven source bootstrap SEs
  # to the coarser precision printed in the corresponding estimation blocks.
  tables = text.split('. bootstrap "')[1:5]
  values = {}
  for (_, _, name, _, usable), table in zip(MODELS, tables, strict=True):
    width = 1 if name == "poisfebootse" else 2
    order = ["_b[LOGR]"] + (["_b[_cons]"] if width == 2 else [])
    assert table.splitlines()[0].split('"')[2].strip(" ,").split() == order
    listing = text.split(". matrix list "+name)[1].strip().splitlines()
    assert listing[0].endswith(f"{name}[1,{width}]")
    assert listing[1].split() == [f"_bs_{i+1}" for i in range(width)]
    row = listing[2].split()
    assert row[0] == "se" and len(row) == 1+width
    values[name] = list(map(Decimal,row[1:]))
    details = re.findall(r"^\s*_bs_(\d+)\s*\|\s*(\d+)\s+\S+\s+\S+\s+(\S+)",table,re.M)
    for j, ((pos, count, token), value) in enumerate(zip(details,values[name],strict=True)):
      assert int(pos) == j+1 and int(count) == usable
      printed = Decimal(token)
      assert abs(value-printed) <= Decimal(".5").scaleb(printed.as_tuple().exponent)
  return values


def check_component(work, ref, raw, records, model, segment):
  stem, kind, _, g, _ = model
  table = stem+"_bootstrap_draws"
  assert records[0]["result_type"] == "LoadResult"
  assert records[0]["data"]["dataset"]["row_count"] == 1730
  created, = [r["data"] for r in records if r["result_type"] == "SqlCreateResult"
              and r["data"]["table_name"] == table]
  assert created["dataset"]["row_count"] == 500*g
  assert records[-1]["result_type"] == "ExportResult"
  assert records[-1]["data"]["path"] == table+".csv"
  assert records[-1]["data"]["dataset"]["row_count"] == 500*g
  segment.write_text("".join(json.dumps(row,allow_nan=False)+"\n" for row in records))
  checker = Path(__file__).with_name("check_"+kind+"_bootstrap.py")
  oracle = ref/f"draws{g}.csv"
  inputs = ([oracle,ref/kind,work/(table+".csv"),segment] if kind == "conditional" else
            [work,oracle,ref/kind,segment,raw])
  subprocess.run([sys.executable,"-B",checker,*inputs],check=True)
  summaries = [r["data"] for r in records if r["result_type"] == "TableResult"
               and "replications" in r["data"]["headers"]]
  summary, = summaries
  row, = summary["rows"]
  return dict(zip(summary["headers"],row,strict=True))


def verify_matrix(pair, model, ref, summary):
  stem, kind, name, g, _ = model
  previous, current = pair
  assert previous["result_type"] == "ActivateResult"
  assert previous["data"]["table_name"] == stem+"_bootstrap_draws"
  assert previous["data"]["dataset"]["row_count"] == 500*g
  assert current["result_type"] == "TableResult"
  data = current["data"]
  fe = kind == "conditional"
  keys = ["bootstrap_se"] if fe else ["se_slope","se_intercept"]
  assert data["headers"] == ["matrix_name","logr"]+([] if fe else ["_cons"])+["firms_per_draw","replications"]
  result, = data["rows"]
  assert result[0] == name and result[-2:] == [g,500]
  assert summary["firms_per_draw"] == g and summary["replications"] == 500
  with (ref/kind/"reference.csv").open(newline="") as f:
    reference = {r["field"]:float(r["value"]) for r in csv.DictReader(f)}
  for k, se in zip(keys,result[1:-2],strict=True):
    assert math.isfinite(se) and se > 0 and se == summary[k]
    assert abs(se-reference[k]) < 1e-9, (k,se,reference[k])
  return result


def audit(work, ref, raw, log, text, events=None):
  old = historical(log)
  if events is None:
    events = [json.loads(line) for line in (work/"result.json").read_text().splitlines()]
  assert all(r["schema_version"] == 1 and "error" not in r for r in events)
  ends = [i+1 for i,r in enumerate(events) if r["result_type"] == "ExportResult"]
  assert len(ends) == 4 and ends[-1]+8 == len(events)
  if text:
    shown = [line.split("\t") for line in (text/"result.text").read_text().splitlines()
             if line.startswith('"pois') and "bootse\"" in line]
    assert len(shown) == 4
  with TemporaryDirectory() as temp:
    for i, model in enumerate(MODELS):
      first = ends[i-1] if i else 0
      summary = check_component(work,ref,raw,events[first:ends[i]],model,Path(temp)/"part.jsonl")
      start = ends[-1]+2*i
      result = verify_matrix(events[start:start+2],model,ref,summary)
      name = model[2]
      if text:
        filename = model[0]+"_bootstrap_draws.csv"
        assert filecmp.cmp(work/filename,text/filename,shallow=False)
        assert shown[i][0] == '"'+name+'"'
        assert [float(x) for x in shown[i][1:]] == result[1:]
      print(name, "native", result[1:-2], "historical", list(map(float,old[name])),
            "historical usable", model[4])


if __name__ == "__main__":
  if not __debug__:
    raise SystemExit("run with assertions enabled")
  parser = argparse.ArgumentParser(description=__doc__)
  for field in ("work","ref","raw","log"):
    parser.add_argument(field,type=Path)
  parser.add_argument("--text",type=Path)
  audit(**vars(parser.parse_args()))
