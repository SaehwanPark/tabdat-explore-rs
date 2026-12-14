"""Check observed and modal bars independently against Nldata and LIMDEP."""
from collections import Counter
import csv
from hashlib import sha256
import json
from pathlib import Path
import sys
from xml.etree import ElementTree as ET


def classifications(source):
  data = source.read_bytes()
  assert sha256(data).hexdigest() == "1fb6f7d5abaf790d4df2c6a13a499ca42c0db4f950d941ba92565c30b4ab6c22"
  tokens = list(map(float, data.split()))
  assert len(tokens) == 1182 * 16
  labels = ["Beach", "Pier", "Private boat", "Charter"]
  rows = []
  for i in range(1182):
    observed = int(tokens[16 * i]) - 1
    income = tokens[16 * i + 15] / 1000
    # Printed ML coefficients in mma15p3mnl.out, with beach normalized to zero.
    indices = [
      0,
      0.8141502579 - 0.1434029096 * income,
      0.7389207684 + 0.09190636288 * income,
      1.341291436 - 0.03163987810 * income,
    ]
    assert max(indices) - sorted(indices)[-2] > 0.036
    modal = indices.index(max(indices))
    rows.append([str(i + 1), labels[observed], labels[modal], str(int(observed == modal))])
  assert sum(int(r[3]) for r in rows) == 484
  return rows


def check_chart(result, name, counts, work):
  ordered = sorted(counts.items(), key=lambda pair: (-pair[1], pair[0]))
  assert result["variable"] == name and result["path"] == name + ".svg"
  assert result["candidate_rows"] == result["plotted_rows"] == 1182 and result["omitted_rows"] == 0
  assert result["categories"] == [{"value": s, "label": s, "count": n} for s, n in ordered]
  root = ET.parse(work / result["path"]).getroot()
  maximum = max(counts.values())
  assert int(root.get("data-max")) == maximum
  groups = root.findall("*[@class='category']")
  assert len(groups) == len(counts)
  previous = 0
  for group, (label, count) in zip(groups, ordered):
    assert group.get("data-label") == label and int(group.get("data-count")) == count
    assert group.get("data-missing") == "false"
    bar = group.find("*[@class='bar']")
    expected = float(root.get("data-bar-width")) * count / maximum
    assert abs(float(bar.get("width")) - expected) <= 1e-10
    assert float(bar.get("y")) > previous
    previous = float(bar.get("y")) + float(bar.get("height"))
    texts = [e.text for e in group.findall("{*}text")]
    assert texts == [label, str(count), f"{100 * count / 1182:.2f}%"]
  print(name, ordered)


if __name__ == "__main__":
  if len(sys.argv) != 2 or not __debug__:
    raise SystemExit("usage: python3 check_bar.py WORK_DIRECTORY")
  work = Path(sys.argv[1])
  rows = classifications(work / "Nldata.asc")
  with (work / "choices.csv").open(newline="") as stream:
    export = csv.reader(stream)
    assert next(export) == ["source_row", "observed", "classified", "hit"]
    assert list(export) == rows
  events = [json.loads(line) for line in (work / "bar.jsonl").read_text().splitlines()]
  charts = [e["data"] for e in events if e["result_type"] == "BarPlotResult"]
  assert len(charts) == 2
  for i, name in enumerate(["observed", "classified"]):
    check_chart(charts[i], name, Counter(r[i + 1] for r in rows), work)
  assert events[-2]["data"]["rows"][0]["mean"] == 484 / 1182
  print("Checked 1182 ordered classifications and six bars with counts, labels, widths and shares")
