"""Read independent raw-token R exports from decade_preparation_reference.R."""
import csv
from pathlib import Path
import sys


def records(path):
  with Path(path).open(newline="") as f:
    return list(csv.DictReader(f))


def verify(reference):
  for case,file,rows in [("full","lags_decade",3460),("selected","lags_analysis",1730)]:
    expected = records(Path(reference)/(case+".csv"))
    actual = records(file+".csv")
    assert len(expected)==len(actual)==rows
    missing = 0
    for a,r in zip(actual,expected,strict=True):
      for key in ["id","year","logr"]:
        assert float(a[key])==float(r[key])
      for k in range(1,6):
        value,ref = a[f"logr_lag{k}"],r[f"logrl{k}"]
        if ref=="":
          assert value==""
          missing+=1
        else:
          assert float(value)==float(ref)
    assert missing==(5190 if case=="full" else 0)
    print(f"{case} panel, {5*rows} lag cells including {missing} unavailable")


if __name__=="__main__":
  verify(sys.argv[1])
