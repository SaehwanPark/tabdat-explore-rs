"""Reconstruct Table 17.2 from the original right-censored spells."""
import csv
from fractions import Fraction
import hashlib
import json
import math
from pathlib import Path
import subprocess
import sys
import tempfile

if not __debug__ or len(sys.argv)!=3:
  raise SystemExit("Usage: python3 check_intervals.py source-directory result-directory (without -O)")
src, work = (Path(p).resolve() for p in sys.argv[1:])
raw = (src/"mma17p2kmextra.do").read_bytes()
assert hashlib.sha256(raw).hexdigest()=="947e32d5c91bcc590be975be284fa4b97200a419b12a3e2c63cab520dd86cf90"
data = raw.decode("latin1").replace("\r","").split("input duration failed\n",1)[1].split("\nend",1)[0]
spells = [tuple(map(int,line.split())) for line in data.splitlines() if line.strip()]
assert len(spells)==80 and sum(d for t,d in spells)==40


def rows(file):
  with file.open(newline="") as stream:
    return list(csv.DictReader(stream))


def close(actual, expected):
  assert math.isclose(float(actual),float(expected),rel_tol=0,abs_tol=2e-14), (actual,expected)


source = rows(work/"censored.csv")
assert len(source)==80
for i,(row,(time,failed)) in enumerate(zip(source,spells),1):
  assert tuple(map(int,row.values()))==(i,time,failed)

with tempfile.TemporaryDirectory() as tmp:
  ref = Path(tmp)/"survival.csv"
  subprocess.run(["Rscript",Path(__file__).with_name("reference.R"),work/"censored.csv",ref],check=True)
  control = rows(ref)
log = list(map(json.loads,(work/"results.jsonl").read_text().splitlines()))
assert len(log)==12 and all(e["schema_version"]==1 and "error" not in e for e in log)
assert log[2]["data"]["rows"]==[[80]]
assert len(control)==9
for i,field in [(4,"survival"),(5,"cumhaz")]:
  curve = log[i]["data"]
  assert curve["summary"]["sample"]["retained_indices"]==list(range(80))
  table, = curve["tables"]
  assert len(table["rows"])==9
  for actual,expected in zip(table["rows"],control):
    for key in ("time","at_risk","failures","censored"):
      assert actual[key]==int(expected["events" if key=="failures" else key])
    close(actual["value"],expected[field])
    close(actual["hazard_increment"],Fraction(int(expected["events"]),int(expected["at_risk"])))

# The printed table stops after three failure times. Its m_j counts
# censors from that event time up to, but excluding, the next event time.
printed = [(80,6,4),(70,5,3),(62,2,1)]
times = sorted({t for t,d in spells if d})
summary = rows(work/"failure_intervals.csv")
report = log[10]["data"]
assert len(times)==len(summary)==len(report["rows"])==5
assert list(summary[0])==report["columns"]==[
  "j","event_time","at_risk","failures","censored_in_interval","remaining","jump","cumhaz","survival"]
S,H = Fraction(1),Fraction(0)
for i,(t,row,view) in enumerate(zip(times,summary,report["rows"])):
  stop = times[i+1] if i+1<len(times) else math.inf
  risk = sum(u>=t for u,d in spells)
  events = sum(u==t and d==1 for u,d in spells)
  lost = sum(t<=u<stop and d==0 for u,d in spells)
  left = sum(u>=stop for u,d in spells)
  if i<len(printed):
    assert (risk,events,lost)==printed[i]
  assert left==risk-events-lost
  jump = Fraction(events,risk)
  H += jump
  S *= 1-jump
  counts = [i+1,t,risk,events,lost,left]
  assert list(map(int,list(row.values())[:6]))==view[:6]==counts
  assert len(view)==9
  for name,value,v in zip(("jump","cumhaz","survival"),(jump,H,S),view[6:]):
    assert float(row[name])==v
    close(v,value)
  r, = [x for x in control if int(x["time"])==t]
  close(row["survival"],r["survival"])
  close(row["cumhaz"],r["cumhaz"])
  print(f"Day {t}, {risk} at risk, failures={events}, censored={lost}, H={H}, S={S}")
assert S==0
print("All three printed risk rows and two additional failure times verified, including all nine R exits.")
