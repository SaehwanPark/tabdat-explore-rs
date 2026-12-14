"""Check the native sts tables and all generated columns on both original inputs."""
import csv
import hashlib
import json
import math
from pathlib import Path
import re


def read(name):
  with open(name + ".csv", encoding="utf-8", newline="") as stream:
    return list(csv.DictReader(stream))


def printed_rows(base, digest):
  log = Path(base + ".txt")
  assert hashlib.sha256(log.read_bytes()).hexdigest() == digest
  pattern = r"\s*\d+(?:\s+\d+){3}(?:\s+(?:\d+\.\d+|\.)){4}\s*"
  return [line.split() for line in log.read_text().splitlines() if re.fullmatch(pattern, line)]


def verify(strikes):
  if strikes:
    base, sample, time, size, k = "mma17p1km", "strikes", "dur", 566, 141
    printed = printed_rows(base, "e0621037ec861ad4cf891e8bce77263e6f9aaa9413e60b3412b1edea4e115d50")
    assert len(printed) == k
    ref = {int(r["t"]): r for r in read("strikes_ref")}
    risk, failures = "risk", "d"
    fields = ["k kse kl ku".split(), "h hse hl hu".split()]
  else:
    base, sample, time, size, k = "mma17p2kmextra", "censored", "duration", 80, 9
    printed = printed_rows(base, "bae7c6334c103c25a69a66f35cc99633c4e2f15aaedceb011be4755348853f80")
    assert len(printed) == 2*k
    ref = {int(r["time"]): r for r in read("reference")}
    risk, failures = "at_risk", "events"
    fields = [[p + suffix for suffix in ("", "_se", "_lower", "_upper")]
              for p in ("survival", "cumhaz")]
  assert len(ref) == k
  log = [json.loads(line) for line in Path(base + ".json").read_text().splitlines()]
  assert all(r["schema_version"] == 1 and "error" not in r for r in log)
  assert [r["result_type"] for r in log] == (
    ["LoadResult", "IsidResult", "StsetResult"] + ["StsListResult"]*2 +
    ["StsGenerateResult"]*10 + ["ExportResult"])
  errors = []

  def check(x, y):
    if y in ("NA", ""):
      assert x in (None, ""), x
      errors.append(0.)
      return
    err = abs(float(x)-float(y))/(1+abs(float(y)))
    assert math.isfinite(err) and err < 1e-12, (len(errors), x, y)
    errors.append(err)

  for j, curve in enumerate(["survival", "cumulative_hazard"]):
    d = log[3+j]["data"]
    assert d["curve"] == curve and d["level"] == 95 and d["by"] is None
    assert d["summary"]["sample"]["retained_indices"] == list(range(size))
    table, = d["tables"]
    assert table["intervals"] == size and table["group"] is None
    assert [r["time"] for r in table["rows"]] == sorted(ref)
    for i, row in enumerate(table["rows"]):
      r = ref[row["time"]]
      counts = [row[name] for name in ("time", "at_risk", "failures", "censored")]
      assert counts[1:] == [int(r[risk]), int(r[failures]), int(r.get("censored", 0))]
      assert row["continued"] == 0
      check(row["hazard_increment"], int(r[failures])/int(r[risk]))
      infer = [row[name] for name in ("value", "standard_error", "lower", "upper")]
      for v, name in zip(infer, fields[j], strict=True):
        check(v, r[name])
      if i+j*k < len(printed):
        line = printed[i+j*k]
        assert counts == list(map(int, line[:4]))
        for v, s in zip(infer, line[4:], strict=True):
          if s == ".":
            assert v is None
          else:
            assert abs(v-float(s)) <= .000050000001, (v, s)
  actual = read(sample + "_sts")
  source = read(sample)
  assert len(actual) == len(source) == size
  names = ["surv", "sesurv", "lbsurv", "ubsurv", "cumhaz", "sehaz", "lbhaz", "ubhaz"]
  generated = {e["data"]["target"]: e["data"]["nonmissing"] for e in log[5:15]}
  assert set(generated) == {*names, "failed_by", "haz"}
  assert all(count == sum(row[name] != "" for row in actual) for name, count in generated.items())
  for i, (row, src) in enumerate(zip(actual, source, strict=True), 1):
    assert int(row["source_row"]) == i
    assert all(float(row[col]) == float(v) for col, v in src.items())
    r = ref[int(src[time])]
    for name, field in zip(names, fields[0]+fields[1], strict=True):
      check(row[name], r[field])
    check(row["haz"], int(r[failures])/int(r[risk]))
    check(row["failed_by"], 1-float(r[fields[0][0]]))
  assert len(errors) == 10*(size+k)
  print(f"{base} matched {8*len(printed)} printed fields, {k*2} table rows, "
        f"{size*10} generated fields. Maximum scaled error {max(errors):.3g}")


if __name__ == "__main__":
  verify(False)
  verify(True)
