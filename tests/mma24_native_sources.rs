#![forbid(unsafe_code)]
mod common;
use common::{TestDir, tabdat_bin};
use serde_json::Value;
use std::{fs, path::PathBuf, process::Output};

const HOUSEHOLDS: &str = include_str!("fixtures/mma24_household/input.csv");
const PEOPLE: &str = include_str!("fixtures/mma24_individual_poisson/input.csv");
const HH: &str = "mma24p1olscluster/households.td";
const IND: &str = "mma24p2poiscluster/individuals.td";

fn script(dir: &TestDir, name: &str, mode: &str) -> Output {
  tabdat_bin()
    .current_dir(dir.path())
    .args([mode, "-f"])
    .arg(
      PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("examples")
        .join(name),
    )
    .output()
    .unwrap()
}
fn success(out: &Output) {
  assert!(
    out.status.success(),
    "{}",
    String::from_utf8_lossy(&out.stderr)
  );
}
fn data(out: &Output) -> Vec<Value> {
  std::str::from_utf8(&out.stdout)
    .unwrap()
    .lines()
    .map(|line| serde_json::from_str(line).unwrap())
    .collect()
}

// Recreate both source schemas from the existing synthetic QR and Poisson
// fixtures. Keep binary64 inputs here so their independent coefficients apply.
fn fixture(dir: &TestDir, all_codes: bool) {
  fs::write(dir.path().join("hh.csv"), HOUSEHOLDS).unwrap();
  fs::write(dir.path().join("people.csv"), PEOPLE).unwrap();
  let mut codes = String::from("label define diploma");
  for i in 0..if all_codes { 10 } else { 8 } {
    codes.push_str(&format!(" {i} \"Grade {i}\""));
  }
  let out=tabdat_bin().current_dir(dir.path()).args(["--json",
    "-c","use hh.csv",
    "-c","sql select sex,age,educ as comped98,farm,hhsize,commune,lnhhexp as lhhexp1,lnexp12m as lhhex12m from active order by source_row into hh",
    "-c","label variable age \"Age of head\"",
    "-c","label define farm_type 0 \"non farm\" 1 \"farm\"",
    "-c","label values farm farm_type",
    "-c",&codes,
    "-c","label values comped98 diploma",
    "-c","save vietnam_ex1.dta",
    "-c","use people.csv",
    "-c","sql select educ as COMPED98,sex as SEX,age as AGE,married as MARRIED,illness as ILLDUM,injury as INJDUM,illdays as ILLDAYS,actdays as ACTDAYS,pharvis as PHARVIS,insurance as HLTHINS,lnhhexp as lnhhinc,commune from active order by source_row into people",
    "-c","save vietnam_ex2.dta"
  ]).output().unwrap();
  success(&out);
}

fn outputs<'a>(events: &'a [Value], kind: &str) -> Vec<&'a Value> {
  events
    .iter()
    .filter(|v| v["result_type"] == kind)
    .map(|v| &v["data"])
    .collect()
}

#[test]
fn native_archives_reopen_and_fit_the_synthetic_cluster_references() {
  let d = TestDir::new();
  fixture(&d, true);
  for (script_name, kind, n, b, se) in [
    (
      HH,
      "RegressionResult",
      35,
      0.412202996644289,
      0.0625699633090959,
    ),
    (
      IND,
      "PoissonResult",
      240,
      0.31344576731788,
      0.105913128787188,
    ),
  ] {
    let out = script(&d, script_name, "--json");
    success(&out);
    let reports = data(&out);
    let signatures = outputs(&reports, "DatasignatureResult");
    assert_eq!(signatures.len(), 2);
    assert_eq!(signatures[0], signatures[1]);
    let saved = &outputs(&reports, "SaveResult")[0]["dataset"];
    assert_eq!(saved, &outputs(&reports, "LoadResult")[1]["dataset"]);
    assert_eq!(saved["row_count"], n + 1);
    let fit = outputs(&reports, kind)[0];
    assert_eq!(fit["observation_count"], n);
    assert_eq!(fit["sample"]["dropped_observations"], 1);
    let contrast = outputs(&reports, "LincomResult")[0];
    assert_eq!(contrast["label"], "LNHHEXP");
    assert!((contrast["estimate"].as_f64().unwrap() - b).abs() < 1e-9);
    assert!((contrast["standard_error"].as_f64().unwrap() - se).abs() < 1e-9);
    if script_name == HH {
      let labels = &outputs(&reports, "LabelResult")[1]["metadata"];
      assert_eq!(
        labels["variable_labels"],
        serde_json::json!([["AGE", "Age of head"]])
      );
      assert_eq!(
        labels["attachments"],
        serde_json::json!([["EDUC", "diploma"], ["FARM", "farm_type"]])
      );
      assert_eq!(contrast["df_residual"], 5);
      assert_eq!(saved["columns"][8]["name"], "HHEXP");
    } else {
      assert_eq!(fit["reference_distribution"], "asymptotic_standard_normal");
      assert_eq!(fit["sample"]["retained_indices"][43], 44);
      assert!(contrast["df_residual"].is_null());
    }
  }
  let hh = fs::read_to_string(d.path().join("households.csv")).unwrap();
  assert_eq!(hh.lines().count(), 37);
  let mut lines = hh.lines();
  assert_eq!(
    lines.next().unwrap(),
    "LNEXP12M,AGE,SEX,HHSIZE,FARM,EDUC,LNHHEXP,COMMUNE"
  );
  assert_eq!(
    lines.next().unwrap(),
    "3.866795,40,2,1,non farm,Grade 8,8.6222,1"
  );
  assert_eq!(lines.nth(2).unwrap(), ",77,1,6,non farm,Grade 2,10.5091,1");
  let people = fs::read_to_string(d.path().join("individuals.csv")).unwrap();
  assert_eq!(people.lines().count(), 242);
  assert_eq!(people.lines().nth(44).unwrap(), ",,,,,,,,,,,");
  assert_eq!(
    people.lines().next().unwrap(),
    "PHARVIS,LNHHEXP,AGE,SEX,MARRIED,EDUC,ILLNESS,INJURY,ILLDAYS,ACTDAYS,INSURANCE,COMMUNE"
  );
}

#[test]
fn missing_dictionary_entry_and_refused_save_stop_later_exports() {
  let d = TestDir::new();
  fixture(&d, false);
  let incomplete = script(&d, HH, "--json");
  assert_eq!(incomplete.status.code(), Some(1));
  let events = data(&incomplete);
  assert_eq!(events.last().unwrap()["error"]["type"], "ScriptError");
  assert_eq!(outputs(&events, "DecodeResult").len(), 2);
  assert!(d.path().join("households.dta").is_file());
  assert!(!d.path().join("households.csv").exists());

  let protected = d.path().join("individuals.dta");
  fs::write(&protected, b"safe").unwrap();
  let refused = script(&d, IND, "--text");
  assert_eq!(refused.status.code(), Some(1));
  assert!(String::from_utf8_lossy(&refused.stderr).contains("individuals.dta"));
  assert_eq!(fs::read(&protected).unwrap(), b"safe");
  assert!(!d.path().join("individuals.csv").exists());
}
