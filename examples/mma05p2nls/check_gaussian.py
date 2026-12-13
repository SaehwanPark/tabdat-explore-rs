"""Check the Gaussian NLS source comparison, named results and current-row output."""
import argparse
import csv
import hashlib
import json
import math
import re
from pathlib import Path
import subprocess
import tempfile

from prepare import convert

ROOT = Path(__file__).resolve().parent
LOG_SHA = "ff043c5927a62a07fa8c74a23dded212f5919801f9e7869b9e1ba43dfa4d4dd3"


def require(ok, message):
  if not ok:
    raise ValueError(message)


def close(value, expected, key):
  expected = float(expected)
  if key == "p":
    tolerance = abs(expected)*1e-7
  elif key == "likelihood":
    tolerance = 1e-8
  else:
    tolerance = 1e-10
  require(math.isfinite(value) and abs(value-expected) <= tolerance,
          f"{key}: {value} vs {expected}")


def compare(fit, report, refs, robust):
  joint = fit["gaussian"]
  name = refs[0]["name"]
  names = ["a", "b", "sigma"]
  coefficients = fit["coefficients"]+[joint["sigma"]]
  require([c["name"] for c in coefficients] == names == joint["joint_parameter_names"],
          "wrong parameter roles")
  require(fit["model"]["parameter_names"]==names[:2] and fit["model"]["predictor_names"]==["x"]
          and fit["model"]["outcome"]=="y" and fit["start_values"]==[1.,0.], "wrong design")
  require(report["name"]==name and report["estimator"]=="gaussian_nls"
          and report["nls_model"]==fit["model"] and report["covariance_parameter_names"]==names,
          "wrong stored design")
  require(report["covariance_matrix"]==joint["joint_covariance_matrix"] and
          fit["covariance_matrix"]==[r[:2] for r in report["covariance_matrix"][:2]],"mean block")
  require(fit["sample"]==report["sample"] and fit["sample"]["retained_indices"]==list(range(10000))
          and fit["sample"]["total_observations"]==10000
          and fit["sample"]["dropped_observations"]==0, "wrong cohort")
  require(fit["observation_count"]==report["observation_count"]==10000 and
          fit["residual_degrees_of_freedom"]==report["df_residual"]==9998, "N or residual df")
  require(fit["inference"]["reference_distribution"]==report["reference_distribution"]==
          "asymptotic_standard_normal" and fit["inference"]["degrees_of_freedom"] is None
          and report["inference_degrees_of_freedom"] is None, "wrong reference")
  require(fit["covariance"]==report["covariance"]==(
          "gaussian_joint_score_sandwich_n_over_n_minus_1" if robust else
          "gaussian_joint_observed_information"), "wrong covariance")
  require(report["nls_covariance_correction"]==fit["covariance_correction"]==
          (10000/9999 if robust else 1), "wrong correction")
  require(fit["log_likelihood"]==joint["log_likelihood"]==report["log_likelihood"]
          and fit["likelihood_ratio"] is None, "likelihood contract")
  close(joint["log_likelihood"],refs[0]["log_likelihood"],"likelihood")
  close(fit["root_mean_squared_error"],refs[0]["rmse"],"RMSE")
  for i,(c,copy,ref) in enumerate(zip(coefficients,report["coefficients"],refs,strict=True)):
    require(all(copy[key]==c[key] for key in ("name","value","standard_error","statistic","p_value")),
            "changed coefficient after storage")
    for field,key in [("value","value"),("standard_error","se"),
                      ("confidence_lower","lower"),("confidence_upper","upper")]:
      close(c[field],ref[key],key)
    if i==2:
      require(c["statistic"] is None and c["p_value"] is None, "sigma has no zero-null test")
      close(joint["sigma_over_standard_error"],ref["ratio"],"scale ratio")
    else:
      close(c["statistic"],ref["ratio"],"z")
      close(c["p_value"],ref["p"],"p")
    for value,parameter in zip(report["covariance_matrix"][i],names,strict=True):
      close(value,ref["cov_"+parameter],"joint covariance")


def check_full_outputs(text, fits):
  # The author also prints a one-slope Wald test in each model. For one
  # restriction it is exactly z^2 with the same two-sided tail probability.
  def rounded(value, token):
    digits = len(token.partition(".")[2])
    require(abs(value-float(token)) <= .5 * 10**(-digits), f"{value} vs {token}")

  blocks = text.split("Number of obs   =")
  require(len(blocks)==3, "expected ordinary and robust ML output")
  for fit,block in zip(fits,blocks[1:],strict=True):
    require(fit["observation_count"]==int(block.split()[0]),"author N")
    lines = block.splitlines()
    _,slope = fit["coefficients"]
    rounded(slope["statistic"]**2,lines[1].split("=")[1].strip())
    rounded(fit["log_likelihood"],lines[2].split("=")[1].split()[0])
    rounded(slope["p_value"],lines[2].split("=")[2].strip())
    coeffs = [*reversed(fit["coefficients"]), fit["gaussian"]["sigma"]]
    printed = [line.split("|")[1].split() for line in lines
               if re.match(r"^\s*(x|_cons)\s*\|",line)][:3]
    for j,(row,c) in enumerate(zip(printed,coeffs,strict=True)):
      require(len(row)==6,"author fit output columns")
      ratio = fit["gaussian"]["sigma_over_standard_error"] if j==2 else c["statistic"]
      for value,index in [(c["value"],0),(c["standard_error"],1),(ratio,2),
                          (c["confidence_lower"],4),(c["confidence_upper"],5)]:
        rounded(value,row[index])
      if j!=2:
        rounded(c["p_value"],row[3])


def run(binary, source, work):
  source_file = source/"mma05data.asc"
  convert(source_file, work/"nls.csv")
  log = (source/"mma05p3nlsbyml.txt").read_bytes()
  require(hashlib.sha256(log).hexdigest()==LOG_SHA,"expected original Gaussian author log")
  subprocess.run(["Rscript", ROOT/"gaussian_reference.R",source_file],cwd=work,check=True)
  result = subprocess.run([binary,"--json","-f",ROOT/"gaussian.td"],cwd=work,check=True,
                          stdout=subprocess.PIPE,text=True)
  rows = [json.loads(line) for line in result.stdout.splitlines()]
  fits = [r["data"] for r in rows if r["result_type"]=="GaussianNlsResult"]
  tables = [r["data"] for r in rows if r["result_type"]=="EstimateTableResult"]
  require(len(fits)==2 and len(tables)==1,"expected two Gaussian fits and one table")
  models = tables[0]["models"]
  require([m["name"] for m in models]==["ordinary","hc1","bnlsbymle","bnlsbymlerobust"],
          "comparison order")
  for base,ml in zip(models[:2],models[2:],strict=True):
    require(base["log_likelihood"] is None and base["reference_distribution"]=="approximate_student_t"
            and base["inference_degrees_of_freedom"]==9998 and
            [r["value"] for r in base["coefficients"]]==[r["value"] for r in ml["coefficients"][:2]],
            "NLS and Gaussian mean solutions")
  with (work/"gaussian_reference.csv").open() as stream:
    refs = list(csv.DictReader(stream))
  for i,fit in enumerate(fits):
    compare(fit,models[i+2],refs[3*i:3*i+3],i==1)
  with (work/"gaussian_predictions.csv").open() as f, (work/"gaussian_predictions_ref.csv").open() as g:
    actual, expected = list(csv.DictReader(f)), list(csv.DictReader(g))
  require(len(actual)==10000,"export row count")
  for i,(row,ref) in enumerate(zip(actual,expected,strict=True)):
    require(int(row["source_row"])==int(ref["source_row"])==i+1,"wrong source order")
    for key in ("y","x"):
      require(float(row[key])==float(ref[key]),f"source {i} {key}")
    for key,field in (("mu","fitted_values"),("residual","residuals")):
      close(float(row[key]),ref[key],key)
      for fit in fits:
        close(fit[field][i],ref[key],field)
  check_full_outputs(log.decode("latin1"), fits)
  # The final comparison prints slope, intercept and sigma in this order.
  block = log.decode("latin1").rsplit("Variable |",1)[1].split("legend:")[0]
  cells = [l.split("|")[1].split() for l in block.splitlines() if "|" in l and l.split("|")[1].strip()]
  require(len(cells)==11 and all(len(c)==2 for c in cells), "printed table shape")
  for col,fit in enumerate(fits):
    g=fit["gaussian"]
    vals=[]
    for c in [*reversed(fit["coefficients"]),g["sigma"]]:
      vals.extend([c["value"],c["standard_error"],c["statistic"] if c["name"]!="sigma"
                   else g["sigma_over_standard_error"]])
    vals.extend([fit["observation_count"],fit["log_likelihood"]])
    for value,pair,tol in zip(vals,cells,[5e-5,5e-5,.005]*3+[0,5],strict=True):
      require(abs(value-float(pair[col]))<=tol,f"author table {value} vs {pair[col]}")
  print("Gaussian NLS: 10000 exact source rows, two full joint covariances, 42 detailed and 22 summary cells, 20000 predictions")


if __name__ == "__main__":
  parser=argparse.ArgumentParser(description=__doc__)
  parser.add_argument("binary",type=Path)
  parser.add_argument("source",type=Path)
  args=parser.parse_args()
  with tempfile.TemporaryDirectory() as tmp:
    run(args.binary.resolve(),args.source.resolve(),Path(tmp))
