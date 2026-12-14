mod common;

use common::{TestDir, tabdat_bin};
use serde_json::{Value, json};
use std::{fmt::Write, fs};

#[test]
fn choice_help_exposes_category_vs_rest_limits_and_scalar_standard_errors() {
  for (flag, name, phrases) in [
    (
      "--describe-command",
      "predict",
      &["pr outcome(code) [se | interval]", "stdp outcome(code)"][..],
    ),
    (
      "--help-topic",
      "predict",
      &[
        "mlogit",
        "clogit",
        "stdp outcome(code)",
        "all other alternatives",
      ],
    ),
    (
      "--help-topic",
      "mlogit",
      &["pr outcome(1) se", "base index", "_lower"],
    ),
    (
      "--help-topic",
      "clogit",
      &["pr se", "pr interval", "log odds", "_upper"],
    ),
  ] {
    let out = tabdat_bin().args(["--json", flag, name]).output().unwrap();
    assert!(out.status.success());
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    let body = v["data"][if flag == "--help-topic" {
      "text"
    } else {
      "syntax"
    }]
    .as_str()
    .unwrap();
    for phrase in phrases {
      assert!(body.contains(phrase), "{name}: {phrase}");
    }
  }
}

#[test]
fn fitted_shares_and_probability_limits_agree_in_wide_and_long_files() {
  let d = TestDir::new();
  let mut wide = "id,mode\n".to_owned();
  let mut long = "id,alt,chosen,second,third\n".to_owned();
  for i in 1..=10 {
    let code = if i <= 2 {
      1
    } else if i <= 5 {
      2
    } else {
      3
    };
    writeln!(wide, "{i},{code}").unwrap();
    for j in [3, 1, 2] {
      writeln!(
        long,
        "{i},{j},{},{},{}",
        i32::from(code == j),
        i32::from(j == 2),
        i32::from(j == 3)
      )
      .unwrap();
    }
  }
  fs::write(d.path().join("wide.csv"), wide).unwrap();
  fs::write(d.path().join("long.csv"), long).unwrap();
  let script = "use wide.csv
mlogit mode, baseoutcome(3)
predict p, pr outcome(3) interval
predict sp, pr outcome(3) se
predict index3, xb outcome(3) interval
predict sx, stdp outcome(3)
head 1
use long.csv
clogit chosen second third, group(id) alternative(alt)
predict p, pr interval
predict sp, pr se
head 1
";
  fs::write(d.path().join("run.td"), script).unwrap();
  let run = |mode: &str| {
    tabdat_bin()
      .args([mode, "-f", "run.td"])
      .current_dir(d.path())
      .output()
      .unwrap()
  };
  let reply = run("--json");
  assert!(
    reply.status.success(),
    "{}",
    String::from_utf8_lossy(&reply.stdout)
  );
  let events: Vec<Value> = String::from_utf8(reply.stdout)
    .unwrap()
    .lines()
    .map(|s| serde_json::from_str(s).unwrap())
    .collect();
  assert_eq!(events.len(), 12);
  for i in [2, 3, 4, 5, 9, 10] {
    assert_eq!(events[i]["schema_version"], 1);
    assert_eq!(events[i]["result_type"], "PredictionResult");
  }
  let wide = &events[6]["data"];
  let long = &events[11]["data"];
  assert_eq!(
    wide["columns"],
    json!([
      "id",
      "mode",
      "p",
      "p_lower",
      "p_upper",
      "sp",
      "index3",
      "index3_lower",
      "index3_upper",
      "sx"
    ])
  );
  let w = four_cells(&wide["rows"][0], 2);
  let l = four_cells(&long["rows"][0], 5);
  for (a, b) in w.iter().zip(l) {
    assert!((a - b).abs() < 1e-10);
  }
  assert!((w[0] - 0.5).abs() < 1e-10 && (w[3] - 0.025f64.sqrt()).abs() < 1e-10);
  assert!((w[1] + w[2] - 1.).abs() < 1e-10 && w[2] > w[0]);
  assert_eq!(four_cells(&wide["rows"][0], 6), [0.; 4]);
  let pretty = run("--text");
  assert!(pretty.status.success());
  let display = String::from_utf8(pretty.stdout).unwrap();
  for col in ["index3_lower", "index3_upper", "p_lower", "p_upper"] {
    assert!(display.contains(col), "{col}");
  }
}

fn four_cells(row: &Value, start: usize) -> [f64; 4] {
  std::array::from_fn(|j| row[start + j].as_f64().unwrap())
}
