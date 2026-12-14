"""Verify RAND summaries, output files, published corrections and rounding gaps."""
import csv
import hashlib
import json
import math
from pathlib import Path
import re
import struct
import subprocess
import sys
import tempfile

if not __debug__ or len(sys.argv) != 3:
  raise SystemExit("Usage: python3 check_visits.py sources results (without -O)")
source, work = (Path(s).resolve() for s in sys.argv[1:])
for name, digest in [
    ("randdata.dta","8364cf9e53e32c794bcf0313a1590adcedf4e0526ba792884c7978cde169a628"),
    ("mma20p1count.asc","c8b1eee8ae1f637f4d4e4c6aa6b2dcbf2b8aa98f276b9369adcb4f02a528c58a"),
    ("mma20p1count.txt","3694a7d94359a23d51c7acb9f4ebfad3443974bb8c4cb575d0a73c764f72658c")]:
  assert hashlib.sha256((source/name).read_bytes()).hexdigest() == digest, name

events = [json.loads(s) for s in (work/"results.jsonl").read_text().splitlines()]
assert len(events)==16 and all(e["schema_version"]==1 and "error" not in e for e in events)
assert events[1]["data"]["unique_groups"] == events[1]["data"]["total_rows"] == 20190
assert events[3]["data"]["rows"] == [[20186,5908,5]]
errors = []


def read(file):
  with file.open(newline="") as stream:
    return list(csv.DictReader(stream))


def compare(ref, stem, index, count):
  control = read(ref/(stem+".csv"))
  data = read(work/("visit_"+stem+".csv"))
  e = events[index]["data"]
  assert len(control) == len(data) == len(e["rows"]) == count
  assert list(control[0]) == list(data[0]) == e["columns"]
  for actual, expected, row in zip(data,control,e["rows"]):
    assert len(row) == len(actual)
    for (field, val), cell in zip(actual.items(), row):
      if field == "variable":
        assert val == expected[field] == cell
        continue
      x, y = float(val), float(expected[field])
      assert x == cell and math.isfinite(x)
      if field in ("n","MDU","fractional") or (stem=="tail" and not field.startswith("pct_")):
        assert x == y, (stem,field,x,y)
      else:
        assert abs(x-y) <= 2e-12*max(1,abs(y)), (stem,field,x,y)
      errors.append(abs(x-y))
  return data


with tempfile.TemporaryDirectory() as temp:
  ref = Path(temp)
  subprocess.run(["Rscript",Path(__file__).with_name("visits_reference.R"),source,ref],check=True)
  stats = compare(ref,"statistics",14,18)
  freq = compare(ref,"frequencies",10,59)
  tail, = compare(ref,"tail",6,1)
  sample = read(work/"visit_sample.csv")
  assert len(sample)==20186 and list(sample[0])==[
    "source_row","person","study_year",*(s["variable"] for s in stats)]
  raw = (ref/"raw.bin").read_bytes()
  assert len(raw) == 8*21*len(sample)
  for i,(row, expected) in enumerate(zip(sample,struct.iter_unpack("<21d",raw)),1):
    assert tuple(map(float,row.values())) == expected, i

log = (source/"mma20p1count.txt").read_text(encoding="latin1")
cells = re.findall(r"^\s*(\d+)\s*\|\s*([\d,]+)\s+([\d.]+)\s+([\d.]+)\s*$",
                   log.split(". tabulate MDU",1)[1].split("Total |",1)[0],re.M)
assert len(cells)==len(freq)
for actual, (k,n,pct,cum) in zip(freq,cells):
  assert int(k)==float(actual["MDU"]) and int(n.replace(",",""))==int(actual["n"])
  assert pct == f'{float(actual["pct"]):.2f}' and cum == f'{float(actual["cumulative_pct"]):.2f}'
section = log.split("same order as Table 20.4",1)[1]
for row in stats:
  match = re.search(r"^\s*"+row["variable"]+r"\s+\|\s+20186\s+([\d.]+)\s+([\d.]+)\s+",section,re.M)
  assert match, row
  for field, shown in zip(("mean","sd"),match.groups()):
    assert round(float(row[field]),len(shown.partition(".")[2])) == float(shown), (row,shown)

# Page 672. One LF per numeric cell, percentages first, then the maximum.
observed = [f'{float(r["pct"]):.1f}' for r in freq[:17]]
assert [float(r["MDU"]) for r in freq[:17]] == list(range(17))
assert (tail["above_21"],tail["at_21"],tail["from_21"]) == ("183","22","205")
assert f'{float(tail["pct_above_21"]):.1f}' == "0.9"
observed.extend([f'{float(tail["pct_from_21"]):.1f}',str(int(float(tail["maximum"])))])
assert hashlib.sha256(("\n".join(observed)+"\n").encode()).hexdigest() == (
  "8c50112108ac1be9fa71cb1dab846ba21cfd874df168c75c1ee1df74f1674905"), "Table 20.3"

# First edition fingerprint in printed order, one "variable mean sd" per LF.
# Check every published change before restoring the original text for hashing.
changed = {
  "LC": (("2.384","2.042"),("1.710","1.962")),
  "IDP": (("0.260","0.439"),("0.220","0.414")),
  "FMDE": (("4.030","3.471"),("3.153","3.641")),
  "CHILD": (("0.401","0.490"),("0.402","0.490")),
}
table = ""
for r in stats:
  name = r["variable"]
  values = tuple(f"{float(r[k]):.3f}" for k in ("mean","sd"))
  if name in changed:
    revised, printed = changed[name]
    assert values == revised, (name,values)
    values = printed
  table += " ".join((name,*values))+"\n"
assert hashlib.sha256(table.encode()).hexdigest() == (
  "063e59f2e6be75452b2244b374015c7ad48d0c3fbc7d6b4fb9070a519e952322"), "Table 20.4"
print(f"{len(sample)*21:,} exact DTA cells, {len(errors)} summary checks, "
      f"max difference {max(errors):.3g}, all 59 log rows and 36 log moments")
print("Printed comparisons confirmed. The 1.0% tail includes 21. After six corrections "
      "35 of 36 rounded moments agree. CHILD rounds to 0.401 vs printed 0.402.")
