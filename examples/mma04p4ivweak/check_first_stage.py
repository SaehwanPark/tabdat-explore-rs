#!/usr/bin/env python3
"""Check first stages against original DATA66 and the housing examples."""
import csv
import hashlib
import json
from pathlib import Path
import shutil
import struct
import subprocess
import sys
import tempfile

from check_table_4_5 import FILES, HERE, near, read

HOUSING = "d19cd25299af57569d93d8f16b4f72d5ffc7f897c9247d8a8e5fddddef43ad11"


def extract_housing(work):
  # Pinned DTA 118 file, 50 little-endian rows. Decode directly for R,
  # independently of TabDat's Stata reader, keeping float precision.
  raw = (work/"hsng.dta").read_bytes()
  block = raw.split(b"<data>")[1].split(b"</data>")[0]
  row = struct.Struct("<14shhifhfiifii")
  assert len(block)==50*row.size
  with (work/"housing.csv").open("w",newline="") as target:
    w = csv.writer(target)
    w.writerow(["division","region","popden","pcturban","faminc","hsngval"])
    for r in row.iter_unpack(block):
      w.writerow([r[i] for i in (1,2,5,6,7,10)])


def run(work,binary,script,kinds):
  def cli(mode):
    return subprocess.check_output([binary,"--"+mode,"-f",HERE/script],cwd=work,text=True)
  events = [json.loads(line) for line in cli("json").splitlines()]
  assert all(e.get("schema_version")==1 and "error" not in e for e in events)
  assert [e["result_type"] for e in events]==[s+"Result" for s in kinds.split()]
  screen = cli("text")
  assert screen.count("First-stage relevance for 2SLS")==4
  assert screen.count("Relevance only.")==4
  return [e["data"] for e in events],screen


def stages(work,d,model,mode):
  ref = read(work/(model+".csv"))
  school = model in ("original","reduced")
  n,k = (3010,30) if school else (50,6)
  q = {"original":3,"reduced":2,"single":4,"multiple":4}[model]
  assert d["observation_count"]==n and d["auxiliary_parameter_count"]==k
  assert d["sample"]["retained_indices"]==list(range(n)) and d["sample"]["dropped_observations"]==0
  assert d["residual_df"]==n-k and d["numerator_df"]==q and d["covariance"]==mode
  assert d["denominator_df"]==(8 if mode=="cluster" else n-k)
  assert d["weak_iv_robust"] is False
  f,p,reason = {
    "nonrobust":("classical","p",None if model!="original" else "singular_first_stage_residuals"),
    "robust":("hc","hp","requires_homoskedastic_covariance"),
    "cluster":("cr","cp","requires_homoskedastic_covariance"),
  }[mode]
  assert d["minimum_eigenvalue_unavailable_reason"]==reason
  if reason:
    assert d["minimum_eigenvalue"] is None
  else:
    near(d["minimum_eigenvalue"],ref[0]["root"])
  assert d["cluster_group_count"]==(9 if mode=="cluster" else None)
  raw_age = school and mode=="robust"
  for x,y in zip(d["rows"],ref,strict=True):
    assert x["endogenous"]==y["endogenous"] and x["unavailable_reason"] is None
    for field,key in (("r_squared","R2"),("adjusted_r_squared","adjR2"),
                      ("partial_r_squared","partial"),("shea_partial_r_squared","shea"),
                      ("adjusted_shea_partial_r_squared","adjShea"),("f_statistic",f)):
      # Use a scale-aware bound only for the raw age polynomial's HC1 Wald F.
      near(x[field],y[key],1e-11,4e-10 if raw_age and key==f else 2e-11)
    near(x["p_value"],y[p],0,3e-8 if raw_age else 2e-9)
  return len(ref)


def reparameterization(original,reduced,contrast):
  # Reconstruct all coefficients and their complete covariance, including
  # intercept = new intercept + 6 * age coefficient.
  assert original["df_residual"]==reduced["df_residual"]==2980
  assert original["sample"]==reduced["sample"]
  old,new = (r["covariance_parameter_names"] for r in (original,reduced))
  assert len(old)==len(new)==30 and set(old)-set(new)=={"exp76"}
  transform = {
    "intercept":[("intercept",1),("age76",6)],
    "grade76":[("grade76",1),("age76",1)],
    "exp76":[("age76",1)],
  }
  t = [[(new.index(key),scale) for key,scale in transform.get(name,[(name,1)])] for name in old]
  v = reduced["covariance_matrix"]
  for i,r in enumerate(t):
    near(sum(reduced["coefficients"][j]["value"]*a for j,a in r),original["coefficients"][i]["value"],
         3e-10,1e-11)
    for j,c in enumerate(t):
      near(sum(a*b*v[u][w] for u,a in r for w,b in c),original["covariance_matrix"][i][j],
           3e-11,1e-11)
  b = original["coefficients"][old.index("grade76")]
  near(contrast["estimate"],b["value"])
  for field in ("standard_error","statistic","p_value"):
    near(contrast[field],b[field],1e-10,1e-10)
  for field in ("root_mse","r_squared"):
    near(original[field],reduced[field])


def check_school(work,d):
  assert d[6]=={"checked":3010,"failed":0}
  count = 0
  for i,mode in enumerate(("nonrobust","robust")):
    a,b = 2+2*i,7+3*i
    count += stages(work,d[a+1],"original",mode)
    count += stages(work,d[b+1],"reduced",mode)
    reparameterization(d[a],d[b],d[b+2])
  return count


def check_housing(work,d):
  count = stages(work,d[3],"single","nonrobust")
  for i,mode in enumerate(("nonrobust","robust","cluster")):
    count += stages(work,d[5+2*i],"multiple",mode)
  # Manual examples 3 and 4 at their displayed precision.
  row = d[3]["rows"][0]
  for field,value in zip(("r_squared","adjusted_r_squared","partial_r_squared","f_statistic","p_value"),
                         (0.6908,0.6557,0.5473,13.2978,0.),strict=True):
    near(row[field],value,5e-5,0)
  near(d[3]["minimum_eigenvalue"],13.2978,5e-5,0)
  for row,raw,adj in zip(d[5]["rows"],(0.3477,0.1893),(0.2897,0.1173),strict=True):
    near(row["shea_partial_r_squared"],raw,5e-5,0)
    near(row["adjusted_shea_partial_r_squared"],adj,5e-5,0)
  near(d[5]["minimum_eigenvalue"],2.51666,5e-6,0)
  return count


def check_centering(work,binary):
  # A change of basis leaves the excluded-instrument tests invariant.
  # Exercise both HC1 equations without the near-collinearity of age and age².
  script = (HERE/"first_stage.td").read_text().splitlines()
  header = script[:script.index('""" into school')+1]
  fits = [line for line in script if line.endswith(" robust")]
  assert len(fits)==2
  lines = header+[
    "assert agesq76 == age76 * age76",
    'sql """SELECT *, age76-29 AS age_shift, (age76-29)^2 AS agesq_shift FROM active""" into centered',
  ]
  for fit in fits:
    lines += [fit.replace(" age76"," age_shift").replace(" agesq76"," agesq_shift"),"estat firststage"]
  (work/"centered.td").write_text("\n".join(lines)+"\n")
  raw = subprocess.check_output([binary,"--json","-f","centered.td"],cwd=work,text=True)
  events = [json.loads(line) for line in raw.splitlines()]
  assert len(events)==8 and events[2]["data"]=={"checked":3010,"failed":0}
  for model,i in (("original",5),("reduced",7)):
    assert events[i]["result_type"]=="FirstStageResult"
    for x,y in zip(events[i]["data"]["rows"],read(work/(model+".csv")),strict=True):
      near(x["f_statistic"],y["hc"],0,2e-11)
      near(x["p_value"],y["hp"],0,2e-10)


def main(binary,source,housing):
  with tempfile.TemporaryDirectory() as directory:
    work = Path(directory)
    for file in ("DATA66.dat","DATA66.dct"):
      shutil.copyfile(source/file,work/file)
      assert hashlib.sha256((work/file).read_bytes()).hexdigest()==FILES[file],file
    shutil.copyfile(housing,work/"hsng.dta")
    assert hashlib.sha256((work/"hsng.dta").read_bytes()).hexdigest()==HOUSING
    extract_housing(work)
    with (work/"DATA66.csv").open("xb") as target:
      subprocess.run(["awk","-f",HERE/"data66_to_csv.awk",work/"DATA66.dat"],stdout=target,check=True)
    subprocess.run(["Rscript","--vanilla",HERE/"reference_table_4_5.R",work,work/"ref"],check=True)
    reference = HERE.parents[1]/"crates/tabdat-stats/tests/fixtures/first_stage_report.R"
    subprocess.run(["Rscript","--vanilla",HERE/"reference_first_stage.R",reference,work],check=True)
    school,screen = run(work,binary,"first_stage.td",
      "Load SqlCreate Regression FirstStage Regression FirstStage Assert "
      "Regression FirstStage Lincom Regression FirstStage Lincom")
    assert "singular first stage residuals" in screen and "6.01496" in screen
    assert check_school(work,school)==10
    check_centering(work,binary)
    home,screen = run(work,binary,"first_stage_hsng.td","Load SqlCreate "+"Regression FirstStage "*4)
    assert "2.51666" in screen and "CR1 Wald" in screen
    assert check_housing(work,home)==7
    print("17 first stages | 3 finite roots | 11 manual values | 23 commands per mode | 5 centered HC1 checks")
    print("3010 identities | 60 reparameterized coefficients | 1800 transformed covariance entries")


if __name__=="__main__":
  if not __debug__ or len(sys.argv)!=4:
    sys.exit("usage: python3 check_first_stage.py BINARY DATA66_DIRECTORY HSNG_DTA")
  main(*(Path(s).resolve(strict=True) for s in sys.argv[1:]))
