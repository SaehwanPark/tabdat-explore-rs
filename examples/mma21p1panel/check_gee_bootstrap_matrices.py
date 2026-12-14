#!/usr/bin/env python3
"""Check all P4 comparisons and person-paired draws on the original panel."""
from pathlib import Path
import json
import re
from statistics import stdev
import subprocess
import sys
import tempfile

from check_ar1_gee_bootstrap import check_replicates, check_summary
from check_gee_p4 import audit as audit_point, OUTPUT
from check_pooled_pivot import HERE, close, printed, rows, sources

PREFIX = ("ind","exch","ar1")
TYPES = ("ClusterBootstrapOlsResult","ExchangeableGaussianGeeBootstrapResult","Ar1GaussianGeeBootstrapResult")
DRAWS = "panel_gee_bootstrap_draws.csv"
MATRICES = "panel_gee_bootstrap_matrices.csv"
B, G, N = 500, 532, 5320


def audit_ols(report,ref):
  checks = rows(ref/"reference.csv")
  paths = {f"/coefficients/{i}/{field}" for i in range(2)
           for field in ("estimate","bootstrap_mean","bias","standard_error","ci_lower","ci_upper")}
  paths |= {f"/covariance_matrix/{i}/{j}" for i in range(2) for j in range(2)}
  paths |= {"/replications","/observation_count"}
  assert len(checks)==18 and {r["path"] for r in checks}==paths
  for row in checks:
    value = report
    for key in row["path"].split("/")[1:]:
      value = value[int(key) if key.isdigit() else key]
    close(value,row["value"],row["path"],1e-11)
  assert report["cluster_sizes"]==[10]*G and report["replicate_observation_counts"]==[N]*B
  assert report["covariance_parameter_names"]==["intercept","lnwg"]


def historical(log,reports,matrices):
  vectors = re.findall(r"(?m)^(\w+bootse)\[1,2\]\s+_bs_1\s+_bs_2\s+se\s+([\d.]+)\s+([\d.]+)",log)
  details = re.findall(r"(?m)^\s*_bs_([12])\s*\|\s+(\d+)\s+([\d.]+)\s+[-\d.]+\s+([\d.]+)",log)
  assert len(vectors)==3 and len(details)==6
  assert "matrix unstrbootse not found\nr(111);" in log
  for i,(name,slope,intercept) in enumerate(vectors):
    assert name==PREFIX[i]+"bootse"==matrices[i]["matrix_name"]
    for j,(value,field) in enumerate(zip((slope,intercept),("slope_se","intercept_se"))):
      number,count,point,se = details[2*i+j]
      assert int(number)==j+1 and int(count)==(72,72,500)[i]
      assert printed(value,se) and not printed(matrices[i][field],value)
      assert printed(reports[i]["coefficients"][1-j]["estimate"],point)


def audit_draws(events,text,work,ref,log):
  assert all(e["schema_version"]==1 and "error" not in e for e in events)
  assert len(events)==50 and events[30]["result_type"]=="SortResult"
  assert tuple(e["result_type"] for e in events[31:34])==TYPES
  reports = [e["data"] for e in events[31:34]]
  assert reports[1]["replicate_cluster_indices"]==reports[2]["replicate_cluster_indices"]
  assert events[42]["result_type"]=="IsidResult"
  assert events[44]["data"]==dict(headers=["paired_fits"],rows=[[1500]])
  for index,file,count in ((45,DRAWS,1500),(48,MATRICES,3)):
    e = events[index]
    assert e["result_type"]=="ExportResult"
    assert e["data"]["path"]==file and e["data"]["dataset"]["row_count"]==count
  note = "unstrbootse was not estimated in the source program (r(111))."
  assert events[49]["data"]==dict(headers=["source_note"],rows=[[note]]) and note in text
  draws,matrices = rows(work/DRAWS),rows(work/MATRICES)
  assert len(draws)==1500 and len(matrices)==3
  assert list(draws[0])==["seq","matrix_name","replicate","observation_count","slope_name","slope","intercept"]
  headers = ["matrix_name","slope_se","intercept_se","slope_name","observations","replications"]
  table = events[47]["data"]
  assert table["headers"]==list(matrices[0])==headers and len(table["rows"])==3
  matrix_text = text.split("\t".join(headers)+"\n")[1].splitlines()
  errors = []
  for i,(prefix,report) in enumerate(zip(PREFIX,reports,strict=True)):
    point = events[7+5*i]["data"]
    assert report["outcome"]=="lnhr" and report["predictors"]==["lnwg"]
    assert report["sample"]==dict(total_observations=N,dropped_observations=0)
    assert report["observation_count"]==N and report["replications"]==B and report["cluster_count"]==G
    assert report["cluster_order"]=="first_seen_complete_case" and report["seed"]=="10001"
    assert report["rng"]=="xoshiro256++/splitmix64/u64-rejection-v1"
    assert report["interval_method"]==("type7_percentile_95" if i else "percentile_r_type7")
    assert report["confidence_level"]==(0.95 if i else 95.0)
    meta = report["coefficient_draws"]
    assert meta["table_name"]==meta["dataset"]["path"]==prefix+"_draws"
    assert meta["replicate_base"]==1 and meta["coefficient_index_base"]==0 and meta["dataset"]["row_count"]==1000
    assert [c["name"] for c in meta["dataset"]["columns"]]==[
      "replicate","observation_count","coefficient_index","term","estimate"]
    assert text.count(f"Saved 1000 coefficient rows in {prefix}_draws.")==1
    for j,c in enumerate(report["coefficients"]):
      close(c["estimate"],point["working"]["coefficients"][j]["value"],"point",1e-11)
    if i==0:
      audit_ols(report,ref/prefix)
    else:
      assert report["entity_variable"]=="id" and report["cluster_index_base"]==0
      assert report["cluster_labels"]==list(map(str,range(1,G+1)))
      assert report["covariance_convention"]=="whole_cluster_pairs_b_minus_1"
      if i==1:
        assert report["cluster_sizes"]==[10]*G and "time_variable" not in report
      else:
        assert report["time_variable"]=="year" and report["time_values"]==list(range(1979,1989))
      errors.append(check_replicates(report,ref/prefix,G,exchangeable=i==1))
      check_summary(report,point,ref/prefix)
    actual = draws[i*B:(i+1)*B]
    name = prefix+"bootse"
    for r,(a,b) in enumerate(zip(actual,rows(ref/prefix/"replicates.csv"),strict=True),1):
      assert int(a["seq"])==i+1 and a["matrix_name"]==name and a["slope_name"]=="lnwg"
      assert int(a["replicate"])==int(b["replication"])==r and int(a["observation_count"])==N
      for j,key in enumerate(("intercept","slope")):
        value = float(a[key])
        close(value,b[key],f"{prefix}.{r}.{key}",1e-10)
        errors.append(abs(value-float(b[key])))
        if i:
          assert value==report["replicate_coefficients"][r-1][j]
    m = matrices[i]
    assert list(m.values())[3:]==["lnwg","5320","500"] and m["matrix_name"]==name
    row = [name,float(m["slope_se"]),float(m["intercept_se"]),"lnwg",N,B]
    assert table["rows"][i]==row
    cells = [v.strip('"') for v in matrix_text[i].split("\t")]
    assert [cells[0],float(cells[1]),float(cells[2]),cells[3],int(cells[4]),int(cells[5])]==row
    for j,key in enumerate(("intercept","slope")):
      se = stdev(float(a[key]) for a in actual)
      close(se,m[key+"_se"],name,1e-13)
      close(se,report["coefficients"][j]["standard_error"],name,1e-13)
  historical(log,reports,matrices)
  return max(errors)


def main(binary,source,points,reference):
  raw,log = sources(source)
  with tempfile.TemporaryDirectory() as folder:
    base = Path(folder)
    for mode in ("text","json"):
      work = base/mode
      work.mkdir()
      subprocess.run(["sh",HERE/"prepare.sh",raw,work/"MOM.csv"],check=True)
      before = (work/"MOM.csv").read_bytes()
      result = subprocess.check_output([binary,"--"+mode,"-f",HERE/"gee_bootstrap_matrices.td"],cwd=work,text=True)
      assert before==(work/"MOM.csv").read_bytes()
      if mode=="text":
        text = result
        continue
      for output in (OUTPUT,DRAWS,MATRICES):
        assert (work/output).read_bytes()==(base/"text"/output).read_bytes()
      events = list(map(json.loads,result.splitlines()))
      audit_point(events[:30],text,work,points,raw,log)
      error = audit_draws(events,text,work,reference,log)
  print(f"Verified 1,500 ordered refits, 3 matrices, 6 SEs. Maximum refit error {error:.3g}.")
  print("All six original point estimates agree with the bootstrap displays.")
  print("Recorded counts 72, 72, 500. No historical SE match or fourth matrix.")


if __name__=="__main__":
  if len(sys.argv)!=5:
    raise SystemExit("usage: check_gee_bootstrap_matrices.py binary author_folder point_reference bootstrap_reference")
  main(*(Path(p).resolve() for p in sys.argv[1:]))
