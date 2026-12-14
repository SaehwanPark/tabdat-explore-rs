"""Run in the same directory as the JSON replay and independent R exports."""
import csv
import json
from pathlib import Path


def read(name):
  with Path(name).open(newline="") as f:
    return list(csv.DictReader(f))


def check():
  events = list(map(json.loads,Path("events").read_text().splitlines()))
  assert len(events) == 17 and all("error" not in e for e in events)
  d = [event["data"] for event in events]
  keys = {"id_variable":"id", "time_variable":"year"}
  assert d[2] == {"action":"set", "metadata":keys, "summary":None}
  assert d[3]["metadata"] == keys
  assert d[3]["summary"] == {
    "observation_count":5320, "entity_count":532, "time_count":10,
    "min_observations_per_entity":10, "max_observations_per_entity":10,
    "is_balanced":True, "common_time_grid":True,
  }
  for action, report in zip(["within","between"], d[5:7], strict=True):
    assert report["dataset"]["panel_metadata"] == keys
    assert report["transform"] == action and report["variables"] == ["lnhr","lnwg"]
  assert d[15] == {"action":"clear", "metadata":None, "summary":None}
  assert d[16] == {"action":"report", "metadata":None, "summary":None}

  actual, reference = read("declared.csv"), read("panel_reference.csv")
  assert len(actual) == len(reference) == 5320
  assert list(actual[0]) == list(reference[0])
  errors = []
  for i, (a, r) in enumerate(zip(actual, reference, strict=True), 1):
    assert int(a["source_row"]) == i
    for key in list(r)[:9]:
      assert float(a[key]) == float(r[key])
    for key in list(r)[9:]:
      errors.append(abs(float(a[key])-float(r[key])))
  assert len(errors) == 21280 and max(errors) < 1e-12
  print(f"{len(errors)} transformations, max error {max(errors):.4g}")

  assert [d[7]["df_residual"],d[9]["inference_degrees_of_freedom"],d[11]["df_residual"]] == [4787,530,5319]
  fe, be = read("panel_fit_reference.csv")
  errors = []
  for idx, ref in [(7,fe),(9,be)]:
    b = next(b for b in d[idx]["coefficients"] if b["name"]=="lnwg")
    errors.extend([abs(b["value"]-float(ref["slope"])),abs(b["standard_error"]-float(ref["standard_error"]))])
  transformed = d[11]["coefficients"][0]
  errors.append(abs(transformed["value"]-float(fe["slope"])))
  errors.append(abs(transformed["standard_error"]*(5319/4787)**0.5-float(fe["standard_error"])))
  assert max(errors) < 1e-10 and len(d[13]["models"]) == 3
  print(f"{len(errors)} fit cells, max error {max(errors):.4g}")


if __name__ == "__main__":
  check()
