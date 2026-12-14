#![forbid(unsafe_code)]

mod common;
use common::{TestDir, tabdat_bin};
use serde_json::Value;
use std::{
  fs,
  path::PathBuf,
  process::{Command, Output},
};

const RAW: &str = include_str!("fixtures/mma23_gamma_re_bootstrap/source.asc");

fn example(name: &str) -> PathBuf {
  PathBuf::from(env!("CARGO_MANIFEST_DIR"))
    .join("examples/mma23p1pannonlin")
    .join(name)
}
fn stage(d: &TestDir, raw: &str) -> Output {
  fs::write(d.path().join("input.asc"), raw).unwrap();
  Command::new("sh")
    .current_dir(d.path())
    .arg(example("prepare.sh"))
    .args(["input.asc", "patents_wide.csv", "--wide"])
    .output()
    .unwrap()
}
fn archive(d: &TestDir, mode: &str) -> Output {
  tabdat_bin()
    .current_dir(d.path())
    .args([mode, "-f"])
    .arg(example("patent_archive.td"))
    .output()
    .unwrap()
}
fn json(out: &Output) -> Vec<Value> {
  std::str::from_utf8(&out.stdout)
    .unwrap()
    .lines()
    .map(|line| serde_json::from_str(line).unwrap())
    .collect()
}
fn success(out: &Output) {
  assert!(
    out.status.success(),
    "{}",
    String::from_utf8_lossy(&out.stderr)
  );
}

#[test]
fn archive_has_the_original_order_float_storage_labels_and_pre_sample_lags() {
  let d = TestDir::new();
  // Free-format records need not correspond to physical lines.
  success(&stage(&d, &RAW.replacen(" 1.01000 ", "\n1.01000 ", 1)));
  let csv = fs::read_to_string(d.path().join("patents_wide.csv")).unwrap();
  assert_eq!(csv.lines().count(), 41);
  assert_eq!(
    csv.lines().next().unwrap(),
    "CUSIP,ARDSSIC,SCISECT,LOGK,SUMPAT,LOGR70,LOGR71,LOGR72,LOGR73,LOGR74,LOGR75,LOGR76,LOGR77,LOGR78,LOGR79,PAT70,PAT71,PAT72,PAT73,PAT74,PAT75,PAT76,PAT77,PAT78,PAT79,id"
  );
  let out = archive(&d, "--json");
  success(&out);
  let reports = json(&out);
  let results = |kind: &str| {
    reports
      .iter()
      .filter(|x| x["result_type"] == kind)
      .map(|x| &x["data"])
      .collect::<Vec<_>>()
  };
  let schemas = results("DescribeResult");
  assert_eq!(schemas.len(), 4);
  for (report, (n, k)) in schemas
    .iter()
    .zip([(40, 26), (400, 9), (400, 22), (400, 21)])
  {
    let ds = &report["dataset"];
    assert_eq!(ds["row_count"], n);
    let columns = ds["columns"].as_array().unwrap();
    assert_eq!(columns.len(), k);
    for col in columns {
      assert_eq!(
        col["data_type"],
        if col["name"] == "year" {
          "TINYINT"
        } else {
          "FLOAT"
        }
      );
    }
  }
  let summaries = results("SummarizeResult");
  assert_eq!(summaries.len(), 4);
  assert_eq!(summaries[0]["rows"][1]["count"], 39);
  assert_eq!(summaries[1]["rows"][3]["count"], 390);
  assert_eq!(summaries[2]["rows"][9]["variable"], "NEWPAT");
  assert_eq!(summaries[2]["rows"][9]["minimum"], 0.5);
  assert_eq!(summaries[3]["rows"][9]["variable"], "LPAT");
  assert_eq!(summaries[3]["rows"][16]["count"], 200);
  let labels = &results("LabelResult").last().unwrap()["metadata"]["variable_labels"];
  assert_eq!(labels.as_array().unwrap().len(), 11);
  assert!(
    labels
      .as_array()
      .unwrap()
      .contains(&serde_json::json!(["LOGRL5", "Ln(R&D) lagged five times"]))
  );
  let saved = &results("SaveResult")[0]["dataset"];
  assert_eq!(saved, &results("LoadResult")[1]["dataset"]);
  assert_eq!(saved["path"], "patr7079.dta");
  let xt = &results("XtSumResult")[0]["rows"];
  assert_eq!(xt[3]["between_n"], 39);
  assert_eq!(xt[16]["mean_t"], 5.0);
  assert_eq!(results("KeepResult")[0]["dataset"]["row_count"], 200);
  assert_eq!(results("TableResult").last().unwrap()["rows"][0][0], 200);
  let check = tabdat_bin()
    .current_dir(d.path())
    .args([
      "--json",
      "-c",
      "use patr7079.dta",
      "-c",
      "sql select id, year, PAT, LPAT, LOGR, LOGRL5 from active order by id, year",
    ])
    .output()
    .unwrap();
  success(&check);
  let rows = &json(&check)[1]["data"]["rows"];
  assert_eq!(rows[0][1], 70);
  assert_eq!(rows[0][2], 0.0);
  assert_eq!(rows[0][3], f64::from(0.5_f32.ln()));
  assert_eq!(rows[0][4], f64::from(-0.379_f32));
  assert!(rows[4][5].is_null());
  assert_eq!(rows[5][5], rows[0][4]);
  assert!(rows[10][5].is_null());
  assert_eq!(rows[399][1], 79);
  let text = TestDir::new();
  success(&stage(&text, RAW));
  let readable = archive(&text, "--text");
  success(&readable);
  let rendered = String::from_utf8(readable.stdout).unwrap();
  assert!(rendered.contains("patr7079.dta") && rendered.contains("Ln(R&D) lagged five times"));
  assert_eq!(
    fs::read(text.path().join("patr7079.dta")).unwrap(),
    fs::read(d.path().join("patr7079.dta")).unwrap()
  );
}

#[test]
fn archive_preserves_existing_data_and_rejects_damaged_histories() {
  let dir = TestDir::new();
  for input in [
    format!("{RAW}\n1 2"),
    RAW.replacen(" 0 0 0 ", " 0 16777217 0 ", 1),
  ] {
    assert!(!stage(&dir, &input).status.success());
    assert!(!dir.path().join("patents_wide.csv").exists());
  }
  success(&stage(&dir, RAW));
  let wide = dir.path().join("patents_wide.csv");
  let original = fs::read_to_string(&wide).unwrap();
  assert!(!stage(&dir, RAW).status.success());
  assert_eq!(fs::read_to_string(&wide).unwrap(), original);
  let target = dir.path().join("patr7079.dta");
  for (corrupt, line) in [
    (original.replacen("-0.37900", "41", 1), 30),
    (original.replacen(",1\n", ",99\n", 1), 5),
  ] {
    fs::write(&wide, corrupt).unwrap();
    let failed = archive(&dir, "--json");
    assert_eq!(failed.status.code(), Some(1));
    let lines = json(&failed);
    let last = lines.last().unwrap();
    assert_eq!(last["error"]["type"], "ScriptError");
    assert_eq!(last["error"]["message"], "sql failed");
    assert_eq!(last["error"]["line"], line);
    assert!(!target.exists());
  }
  fs::write(&wide, original).unwrap();
  fs::write(&target, b"keep me").unwrap();
  let failed = archive(&dir, "--json");
  assert_eq!(failed.status.code(), Some(1));
  assert!(
    json(&failed)
      .iter()
      .all(|r| r["result_type"] != "XtSumResult")
  );
  assert_eq!(fs::read(&target).unwrap(), b"keep me");
}
