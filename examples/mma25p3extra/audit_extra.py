"""Shared, development-only checks for the NSW and CPS supplement."""
from pathlib import Path
import sys

sys.path.insert(0,str(Path(__file__).resolve().parents[1]/"mma25p2matching"))
from audit import near, read_csv, read_pinned, rounds

LOG = "2711e0d58518e32897c337976a8a776f3999bf24e37cf608d55a5d84636b6cc1"
FILES = {
  "propensity_cps.dta":"4c209209bd3f840fbf9f83c88e248274593a597da5cf6a6160641b979330e32c",
  "propensity_cps.asc":"0e1b3bdd12903991386426b757456a762d646565ee3ae6c4b58d76ae47fd2b98",
  "nswre74_control.dta":"a9f2a6e9747485f426debbe530f7a756f4106c87dc43fe0d60c52453201f0518",
  "nswre74_treated.dta":"d8b05ca03c93805265e814cdce22e1212e6bafa49e3f37eea12d663e373c99b5",
  "nswre74_all.asc":"b6289cfe047a407bfd1ac64974634533404ac7e245b1daf0e06684cae3ca23ed",
}
FIELDS = ["count","mean","std_dev","minimum","maximum"]


def sources(root,names):
  import hashlib
  for name in names:
    assert hashlib.sha256((root/name).read_bytes()).hexdigest()==FILES[name], name
  return read_pinned(root/"mma25p3extra.txt",LOG)


def compare_summaries(reports,ref,lines,spans):
  reference = iter(read_csv(ref/"summaries.csv"))
  n = 0
  for report,(first,last) in zip(reports,spans,strict=True):
    logged = [s.replace("|"," ").split() for s in lines[first-1:last] if "|" in s]
    for a,printed in zip(report["rows"],logged,strict=True):
      e = next(reference)
      assert a["variable"]==e["variable"]==printed[0]
      for key,v in zip(FIELDS,printed[1:],strict=True):
        near(a[key],e[key],(first,e["variable"],key),rtol=1e-11,atol=1e-12)
        assert rounds(a[key],v), (first,e["variable"],key,a[key],v)
        n += 1
  assert next(reference,None) is None
  return n
