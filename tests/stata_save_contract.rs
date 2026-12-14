#![forbid(unsafe_code)]

mod common;
use common::{TestDir, tabdat_bin};
use serde_json::Value;
use std::{fs, path::Path};
use tabdat_language::parse_command;
use tabdat_runtime::{CellValue as Cell, ExecutionResult, RuntimeError, Session};

const SOURCE: &str = concat!(
  env!("CARGO_MANIFEST_DIR"),
  "/crates/tabdat-runtime/tests/fixtures/stata_labels_v110.dta"
);

fn run(session: &mut Session, text: &str) -> ExecutionResult {
  session
    .execute(parse_command(text).unwrap())
    .unwrap_or_else(|e| panic!("{text}: {e}"))
}
fn read_source(session: &mut Session) {
  run(session, &format!("use \"{SOURCE}\""));
}

#[test]
fn stata_save_roundtrips_a_labelled_fixture_with_predictions_through_a_script() {
  let dir = TestDir::new();
  let target = "sub dir/고용, 자료.DTA";
  let script = format!(
    r#"use "{SOURCE}"
label variable rate "비율"
label define other 2 "두 번째" -9 "기타"
label list
regress rate id, noconstant
predict fitted
head 5
save "{target}"
describe
lincom id
use "{target}"
head 5
label list
decode status, generate(employment)
head 5
"#
  );
  fs::write(dir.path().join("job.td"), script).unwrap();
  let out = tabdat_bin()
    .current_dir(dir.path())
    .args(["--json", "-f", "job.td"])
    .output()
    .unwrap();
  assert!(
    out.status.success(),
    "{}\n{}",
    String::from_utf8_lossy(&out.stdout),
    String::from_utf8_lossy(&out.stderr)
  );
  let reports = std::str::from_utf8(&out.stdout)
    .unwrap()
    .lines()
    .map(|line| serde_json::from_str::<Value>(line).unwrap())
    .collect::<Vec<_>>();
  assert_eq!(reports.len(), 15);
  assert_eq!(reports[7]["result_type"], "SaveResult");
  assert_eq!(reports[7]["data"]["path"], target);
  assert_eq!(
    reports[7]["data"]["dataset"],
    reports[10]["data"]["dataset"]
  );
  assert_eq!(reports[8]["data"]["dataset"]["path"], SOURCE);
  assert_eq!(reports[9]["result_type"], "LincomResult");
  assert_eq!(reports[6]["data"], reports[11]["data"]);
  let mut expected = reports[3]["data"]["metadata"].clone();
  // Stata files keep value-label keys in ascending numeric order.
  expected["value_sets"][0]["mappings"]
    .as_array_mut()
    .unwrap()
    .reverse();
  assert_eq!(reports[12]["data"]["metadata"], expected);
  assert_eq!(reports[14]["data"]["rows"][0][5], "part time");
  assert_eq!(reports[14]["data"]["rows"][1][5], "full time");
  assert_eq!(reports[14]["data"]["rows"][2][5], Value::Null);
  assert!(
    fs::read(dir.path().join(target))
      .unwrap()
      .starts_with(b"<stata_dta><header><release>118</release>")
  );
}

#[test]
fn stata_storage_widens_reserved_values_and_preserves_exact_rows() {
  let dir = TestDir::new();
  let mut s = Session::new();
  read_source(&mut s);
  run(
    &mut s,
    r#"sql select true flag, 100::tinyint b, -127::tinyint t, 32740::smallint i, 2147483620::integer j, 43::bigint k, 2.5::float f, 1::double d, '  자료  ' as "한글" union all select false, 101::tinyint, (-128)::tinyint, 32741::smallint, 2147483621::integer, 9007199254740992::bigint, 3e38::float, 0.25, repeat('가',681)||'ab' union all select null,null,null,null,null,null,null,null,null into wide"#,
  );
  let path = dir.path().join("wide.dta");
  let ExecutionResult::Save(saved) = run(&mut s, &format!("save {}", path.display())) else {
    panic!()
  };
  assert_eq!(
    saved
      .dataset
      .columns
      .iter()
      .map(|c| c.data_type.as_str())
      .collect::<Vec<_>>(),
    [
      "TINYINT", "SMALLINT", "SMALLINT", "INTEGER", "DOUBLE", "DOUBLE", "DOUBLE", "DOUBLE",
      "VARCHAR"
    ]
  );
  assert_eq!(saved.dataset.columns.last().unwrap().name, "한글");
  let ExecutionResult::Load(loaded) = run(&mut s, &format!("use {}", path.display())) else {
    panic!()
  };
  assert_eq!(saved.dataset, loaded.dataset);
  let ExecutionResult::Head(rows) = run(&mut s, "head 4") else {
    panic!()
  };
  assert_eq!(
    rows.rows,
    [
      vec![
        Cell::SignedInteger(1),
        Cell::SignedInteger(100),
        Cell::SignedInteger(-127),
        Cell::SignedInteger(32740),
        Cell::Float(2147483620.),
        Cell::Float(43.),
        Cell::Float(2.5),
        Cell::Float(1.),
        Cell::Text("  자료  ".into())
      ],
      vec![
        Cell::SignedInteger(0),
        Cell::SignedInteger(101),
        Cell::SignedInteger(-128),
        Cell::SignedInteger(32741),
        Cell::Float(2147483621.),
        Cell::Float(9007199254740992.),
        Cell::Float(f64::from(3e38f32)),
        Cell::Float(0.25),
        Cell::Text(format!("{}ab", "가".repeat(681)))
      ],
      vec![Cell::Null; 9],
    ]
  );
}

#[test]
fn stata_save_keeps_a_zero_row_schema_and_attached_labels() {
  let dir = TestDir::new();
  let mut s = Session::new();
  read_source(&mut s);
  run(&mut s, "keep if id < 0");
  let expected = s.state().labels;
  let path = dir.path().join("empty.dta");
  fs::write(&path, "old").unwrap();
  run(&mut s, &format!("save {}, replace", path.display()));
  let ExecutionResult::Load(load) = run(&mut s, &format!("use {}", path.display())) else {
    panic!()
  };
  assert_eq!(load.dataset.row_count, 0);
  assert_eq!(load.dataset.columns.len(), 4);
  assert_eq!(s.state().labels, expected);
}

fn failed_save(s: &mut Session, path: &Path, why: &str) {
  let before = s.state();
  let err = s
    .execute(parse_command(&format!("save {}, replace", path.display())).unwrap())
    .unwrap_err();
  assert!(
    matches!(err, RuntimeError::StataWrite { .. }) && err.to_string().contains(why),
    "{why}: {err}"
  );
  assert_eq!(s.state(), before);
  assert_eq!(fs::read(path).unwrap(), b"original");
  assert_eq!(fs::read_dir(path.parent().unwrap()).unwrap().count(), 1);
}

#[test]
fn stata_save_rejects_lossy_scalars_and_names_without_overwriting() {
  let dir = TestDir::new();
  let path = dir.path().join("guard.dta");
  fs::write(&path, b"original").unwrap();
  for (value, why) in [
    ("9007199254740993::ubigint as x", "row 1, column x"),
    ("-9007199254740993::bigint as x", "exact range"),
    ("'NaN'::double as x", "nonfinite"),
    ("1e308::double as x", "out-of-range"),
    ("'' as x", "empty string"),
    ("chr(0) as x", "NUL"),
    ("repeat('雪',682) as x", "2,045"),
    ("1.25::decimal(8,2) as x", "DECIMAL"),
    ("'abc'::blob as x", "BLOB"),
    ("1 as \"gross pay\"", "variable name"),
    ("1 as \"_n\"", "variable name"),
    ("1 as str12", "variable name"),
    ("1 as abcdefghijklmnopqrstuvwxyz1234567", "variable name"),
  ] {
    let mut s = Session::new();
    read_source(&mut s);
    run(&mut s, &format!("sql select {value} into trial"));
    failed_save(&mut s, &path, why);
  }
}

#[test]
fn stata_save_preserves_the_fit_panel_dictionary_and_file_on_success_and_failure() {
  let dir = TestDir::new();
  let path = dir.path().join("panel.dta");
  let mut s = Session::new();
  read_source(&mut s);
  run(&mut s, "generate period = id + 1");
  run(&mut s, "panel id period");
  run(&mut s, "regress rate id, noconstant");
  let signature = run(&mut s, "datasignature");
  let before = s.state();
  let command = format!("save {}", path.display());
  run(&mut s, &command);
  assert_eq!(s.state(), before);
  let original = fs::read(&path).unwrap();
  assert!(matches!(
    s.execute(parse_command(&command).unwrap()),
    Err(RuntimeError::SaveTargetExists { .. })
  ));
  assert_eq!(fs::read(&path).unwrap(), original);
  assert_eq!(s.state(), before);
  fs::write(&path, b"original").unwrap();
  run(&mut s, "label values note status");
  failed_save(&mut s, &path, "numeric storage");
  run(&mut s, "label values note, clear");
  run(&mut s, "label define other 1.5 \"partial\"");
  failed_save(&mut s, &path, "integer keys");
  run(
    &mut s,
    "label define other 2147483621 \"reserved\", replace",
  );
  failed_save(&mut s, &path, "nonmissing");
  run(&mut s, "label drop other");
  run(
    &mut s,
    &format!("label variable id \"{}\"", "한".repeat(81)),
  );
  failed_save(&mut s, &path, "80 characters");
  assert_eq!(run(&mut s, "datasignature"), signature);
  assert!(matches!(
    run(&mut s, "lincom id"),
    ExecutionResult::Lincom(_)
  ));
}

#[test]
fn stata_save_is_discoverable_and_reports_located_failure_without_later_effects() {
  let cmd = tabdat_bin()
    .args(["--json", "--describe-command", "save"])
    .output()
    .unwrap();
  assert!(cmd.status.success());
  let schema: Value = serde_json::from_slice(&cmd.stdout).unwrap();
  assert_eq!(schema["data"]["syntax"], "save filename [, replace]");
  assert_eq!(
    schema["data"]["options"],
    serde_json::json!([{"name":"replace","required":false}])
  );
  let help = tabdat_bin()
    .args(["--json", "--help-topic", "save"])
    .output()
    .unwrap();
  let text: Value = serde_json::from_slice(&help.stdout).unwrap();
  let text = text["data"]["text"].as_str().unwrap();
  for part in [".dta", "118", "2,045", "label list", "replace", ".parquet"] {
    assert!(text.contains(part), "{part}");
  }

  let dir = TestDir::new();
  fs::write(
    dir.path().join("job.td"),
    format!("use \"{SOURCE}\"\nrun save.td\n"),
  )
  .unwrap();
  fs::write(dir.path().join("save.td"),"sql select id, if(id=1,'',note) as note from active into rows2\nsave checked.dta\nsave never.parquet\n").unwrap();
  let out = tabdat_bin()
    .current_dir(dir.path())
    .args(["--json", "-f", "job.td"])
    .output()
    .unwrap();
  assert_eq!(out.status.code(), Some(1));
  let lines = std::str::from_utf8(&out.stdout)
    .unwrap()
    .lines()
    .collect::<Vec<_>>();
  assert_eq!(lines.len(), 3);
  let failure: Value = serde_json::from_str(lines[2]).unwrap();
  assert_eq!(failure["error"]["type"], "ScriptError");
  for label in ["save.td", "row 2, column note", "empty string"] {
    assert!(lines[2].contains(label), "{}", lines[2]);
  }
  for name in ["never.parquet", "checked.dta"] {
    assert!(!dir.path().join(name).exists());
  }
}
