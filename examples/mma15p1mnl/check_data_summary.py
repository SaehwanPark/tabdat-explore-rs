"""Audit the Table 15.1 source, native grouped summaries and Stata log."""
import csv
from decimal import Decimal
import hashlib
import json
import math
from pathlib import Path
import re
import statistics
import struct
import sys


work = Path(sys.argv[1])
source = (work / "Nldata.asc").read_bytes()
author_log = (work / "mma15p1mnl.txt").read_bytes()
assert hashlib.sha256(source).hexdigest() == (
  "1fb6f7d5abaf790d4df2c6a13a499ca42c0db4f950d941ba92565c30b4ab6c22"
)
assert hashlib.sha256(author_log).hexdigest() == (
  "f1a9f8edaf0cac9359cfedfd262bc640a79132abfb5194c4b799dc0c8e628247"
)

names = ("mode", "price", "crate", "dbeach", "dpier", "dprivate", "dcharter",
         "pbeach", "ppier", "pprivate", "pcharter", "qbeach", "qpier", "qprivate", "qcharter", "income")
variables = ("ydiv1000", *names[7:15], *names[3:7])
modes = ("all", "beach", "pier", "private", "charter")
counts = (1182, 134, 178, 418, 452)
fields = ("count", "mean", "std_dev", "minimum", "maximum")
columns = ("mode_code", "mode_label", "variable", *fields)


def read_csv(name):
  with (work / name).open(newline="") as stream:
    return list(csv.DictReader(stream))


def float32(value):
  return struct.unpack("<f", struct.pack("<f", value))[0]


tokens = source.split()
assert len(tokens) == counts[0] * len(names)
reference_source = [
  dict(zip(names, map(float, tokens[i:i + len(names)]), strict=True))
  for i in range(0, len(tokens), len(names))
]
loaded = read_csv("Nldata.csv")
for i, (observed, expected) in enumerate(zip(loaded, reference_source, strict=True), 1):
  assert list(observed) == ["source_row", *names] and int(observed["source_row"]) == i
  assert all(float(observed[name]) == expected[name] for name in names)
  assert tuple(expected[name] for name in names[3:7]) == tuple(
    float(expected["mode"] == mode) for mode in range(1, 5)
  )

records = [json.loads(line) for line in (work / "data_summary.jsonl").read_text().splitlines()]
assert all(record["schema_version"] == 1 and "error" not in record for record in records)
identity, = [record["data"] for record in records if record["result_type"] == "IsidResult"]
assert identity["variables"] == ["source_row"]
assert identity["total_rows"] == identity["unique_groups"] == counts[0]
assert identity["missing_key_rows"] == 0
preview, = [record["data"] for record in records if record["result_type"] == "PreviewResult"]
assert preview["columns"] == list(columns)

native = read_csv("fishing_data_summary.csv")
assert len(native) == len(preview["rows"]) == len(modes) * len(variables)
assert list(native[0]) == list(columns)
for csv_row, json_row in zip(native, preview["rows"], strict=True):
  actual = [int(csv_row["mode_code"]), csv_row["mode_label"], csv_row["variable"],
            int(csv_row["count"]), *(float(csv_row[name]) for name in fields[1:])]
  assert actual == json_row, (actual, json_row)

historical = {}
historical_mode = "all"
section = author_log.decode("ascii").split("Following commands give Table 15.1", 1)[1]
section = section.split("MULTINOMIAL LOGIT: ALTERNATIVE-INVARIANT REGRESSOR", 1)[0]
for line in section.splitlines():
  if line.startswith("-> mode = "):
    historical_mode = line.removeprefix("-> mode = ").strip()
  row = re.fullmatch(r"\s*(\w+)\s+\|\s+([0-9]+)\s+(\S+)\s+(\S+)\s+(\S+)\s+(\S+)\s*", line)
  if row:
    name, *values = row.groups()
    key = (historical_mode, name)
    assert key not in historical
    historical[key] = tuple(values)
assert list(historical) == [(mode, name) for mode in modes for name in variables]

max_difference = 0.0
max_display_fraction = 0.0
for i, row in enumerate(native):
  code, position = divmod(i, len(variables))
  label = modes[code]
  name = variables[position]
  assert (int(row["mode_code"]), row["mode_label"], row["variable"]) == (code, label, name)
  group = [person for person in reference_source if code == 0 or person["mode"] == code]
  values = [
    float32(float32(person["income"]) / 1000) if name == "ydiv1000" else float32(person[name])
    for person in group
  ]
  reported_count, *printed = historical[label, name]
  assert len(values) == int(row["count"]) == int(reported_count) == counts[code]
  expected = (statistics.mean(values), statistics.stdev(values), min(values), max(values))
  for field, expected_value, token in zip(fields[1:], expected, printed, strict=True):
    actual = float(row[field])
    difference = abs(actual - expected_value)
    assert math.isfinite(actual) and difference <= 1e-10, (label, name, field, actual, expected_value)
    max_difference = max(max_difference, difference)

    printed_value = Decimal(token)
    unit = float(Decimal(1).scaleb(printed_value.as_tuple().exponent))
    display_fraction = abs(actual - float(printed_value)) / unit
    assert display_fraction <= 0.500001, (label, name, field, actual, token, display_fraction)
    max_display_fraction = max(max_display_fraction, display_fraction)

print("Verified 1,182 source records, 325 summary quantities and all author-log rows.")
print(f"Maximum independent numerical difference {max_difference:.3g}")
print(f"Maximum historical display difference {max_display_fraction:.4f} units of the last digit")
