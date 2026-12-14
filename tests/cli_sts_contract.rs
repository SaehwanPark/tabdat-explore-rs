mod common;
use common::{TestDir, tabdat_bin};
use serde_json::Value;
use std::{fs, process::Output};

const INPUT: &str = include_str!("fixtures/censored_survival/input.csv");
const EXAMPLE: &str = include_str!("../examples/mma17p2kmextra/sts.td");
const STRIKES: &str = include_str!("../examples/mma17p1km/sts.td");

fn run(script: &str, mode: &str) -> (Output, Option<String>) {
  let dir = TestDir::new();
  fs::write(dir.path().join("censored.csv"), INPUT).unwrap();
  fs::write(
    dir.path().join("strikes.csv"),
    "source_row,dur,gdp\n1,4,0\n2,2,1\n3,2,1\n",
  )
  .unwrap();
  fs::write(dir.path().join("test.td"), script).unwrap();
  let out = tabdat_bin()
    .current_dir(dir.path())
    .args([mode, "-f", "test.td"])
    .output()
    .unwrap();
  let csv = [
    "censored_sts.csv",
    "strikes_sts.csv",
    "failure_intervals.csv",
  ]
  .iter()
  .find_map(|p| fs::read_to_string(dir.path().join(p)).ok());
  (out, csv)
}
fn events(out: &Output) -> Vec<Value> {
  assert!(out.status.success(), "{out:?}");
  String::from_utf8_lossy(&out.stdout)
    .lines()
    .map(|line| serde_json::from_str(line).unwrap())
    .collect()
}
fn close(x: f64, y: f64) {
  assert!((x - y).abs() < 1e-12 * (1. + y.abs()), "{x} vs {y}");
}
#[test]
fn exact_source_commands_match_censoring_control_in_json_text_and_csv() {
  let (out, csv) = run(EXAMPLE, "--json");
  let log = events(&out);
  assert_eq!(log.len(), 16);
  let reference = include_str!("fixtures/censored_survival/reference.csv")
    .lines()
    .skip(1)
    .map(|l| {
      l.split(',')
        .map(|s| s.parse::<f64>().unwrap())
        .collect::<Vec<_>>()
    })
    .collect::<Vec<_>>();
  for (i, curve, start) in [(3, "survival", 4), (4, "cumulative_hazard", 8)] {
    assert_eq!(log[i]["result_type"], "StsListResult");
    let d = &log[i]["data"];
    assert_eq!(d["curve"], curve);
    assert_eq!(d["level"], 95.);
    let rows = d["tables"][0]["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 5);
    for (r, v) in rows.iter().zip(&reference) {
      for (j, k) in ["time", "at_risk", "failures", "censored"]
        .iter()
        .enumerate()
      {
        assert_eq!(r[k].as_f64().unwrap(), v[j]);
      }
      for (j, k) in ["value", "standard_error", "lower", "upper"]
        .iter()
        .enumerate()
      {
        close(r[k].as_f64().unwrap(), v[start + j]);
      }
      close(r["hazard_increment"].as_f64().unwrap(), v[2] / v[1]);
    }
  }
  for log in &log[5..15] {
    assert_eq!(log["result_type"], "StsGenerateResult");
    assert_eq!(log["data"]["nonmissing"], 6);
    assert_eq!(
      log["data"]["summary"]["sample"]["retained_indices"],
      serde_json::json!([0, 1, 2, 3, 4, 5])
    );
  }
  let (out, txt) = run(EXAMPLE, "--text");
  assert!(out.status.success(), "{out:?}");
  let body = String::from_utf8_lossy(&out.stdout);
  for phrase in [
    "Kaplan-Meier survival",
    "Greenwood SE",
    "Nelson-Aalen cumulative hazard",
    "95% pointwise CI",
    "Generated cumhaz",
  ] {
    assert!(body.contains(phrase), "{phrase}\n{body}");
  }
  assert_eq!(csv, txt);
  let csv = csv.unwrap();
  assert_eq!(csv.lines().count(), 7);
  for (line, row) in csv.lines().skip(1).zip(INPUT.lines().skip(1)) {
    assert!(line.starts_with(&format!("{row},")));
    let v = line
      .split(',')
      .map(|s| s.parse::<f64>().unwrap())
      .collect::<Vec<_>>();
    assert_eq!(v.len(), 13);
    let r = &reference[v[1] as usize - 1];
    for (a, b) in v[3..].iter().zip([
      r[4],
      r[6],
      r[7],
      r[5],
      r[8],
      r[2] / r[1],
      r[10],
      r[11],
      r[9],
      1. - r[4],
    ]) {
      close(*a, b);
    }
  }
}

#[test]
fn all_events_and_terminal_limits_are_visible_in_both_scripts() {
  let (out, csv) = run(STRIKES, "--json");
  let log = events(&out);
  let final_row = &log[3]["data"]["tables"][0]["rows"][1];
  assert_eq!(final_row["value"], 0.);
  for field in ["standard_error", "lower", "upper"] {
    assert!(final_row.get(field).unwrap().is_null());
  }
  assert_eq!(log[6]["data"]["nonmissing"], 2);
  assert_eq!(
    log[4]["data"]["tables"][0]["rows"][1]["hazard_increment"],
    1.
  );
  assert!(
    csv
      .unwrap()
      .lines()
      .nth(1)
      .unwrap()
      .starts_with("1,4,0,0.0,,,,")
  );
  let (out, _) = run(
    "use censored.csv\nstset duration, failure(failed)\nsts list, by(failed) failure level(90)\n",
    "--text",
  );
  assert!(out.status.success(), "{out:?}");
  let body = String::from_utf8_lossy(&out.stdout);
  for phrase in [
    "failed = 0",
    "failed = 1",
    "90% pointwise CI",
    "failure probability",
  ] {
    assert!(body.contains(phrase), "{body}");
  }
}
#[test]
fn declaration_and_column_failures_prevent_later_exports() {
  for step in [
    "sts list",
    "stset duration\nsts gen duration = h",
    "stset duration\nsts gen a = s, by(missing)",
  ] {
    let (out, csv) = run(
      &format!("use censored.csv\n{step}\nexport censored_sts.csv\n"),
      "--json",
    );
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stdout).contains("sts:"));
    assert!(csv.is_none());
  }
}
#[test]
fn catalog_schema_and_help_show_both_actions() {
  let out = tabdat_bin()
    .args(["--json", "--describe-command", "sts"])
    .output()
    .unwrap();
  let log = events(&out);
  let d = &log[0]["data"];
  for phrase in ["sts list", "sts generate", "by(group)", "level(95)"] {
    assert!(d["syntax"].as_str().unwrap().contains(phrase));
  }
  let out = tabdat_bin()
    .args(["--json", "--help-topic", "sts"])
    .output()
    .unwrap();
  let body = String::from_utf8_lossy(&out.stdout);
  assert!(out.status.success() && body.contains("stset") && body.contains("lb(s)"));
}

#[test]
fn duration_tables_retain_unknown_status_and_reject_overlapping_causes() {
  let input = include_str!("fixtures/duration_exponential/input.csv");
  let script = include_str!("../examples/mma17p4duration/tables.td");
  let dir = TestDir::new();
  let run = |source: &str| {
    fs::write(dir.path().join("duration.csv"), source).unwrap();
    fs::write(dir.path().join("tables.td"), script).unwrap();
    tabdat_bin()
      .current_dir(dir.path())
      .args(["--json", "-f", "tables.td"])
      .output()
      .unwrap()
  };
  let path = dir.path().join("duration_tables.csv");
  let bad = run(&input.replacen("1,10,0,0,0,0,", "1,10,1,1,0,0,", 1));
  assert!(!bad.status.success() && !path.exists());
  let out = run(input);
  let log = events(&out);
  assert_eq!(log[4]["data"]["rows"].as_array().unwrap().len(), 10);
  let groups = log[7]["data"]["tables"].as_array().unwrap();
  assert_eq!(groups.len(), 2);
  assert_eq!(log[3]["data"]["summary"]["observation_count"], 400);
  let mut n = 0;
  for g in groups {
    let key = g["group"].as_str().unwrap();
    let obs = input
      .lines()
      .skip(1)
      .map(|l| l.split(',').collect::<Vec<_>>())
      .filter(|row| row[6] == key)
      .collect::<Vec<_>>();
    assert_eq!(g["intervals"], obs.len());
    n += obs.len();
    for p in g["rows"].as_array().unwrap() {
      let t = p["time"].as_f64().unwrap();
      let at_risk = obs
        .iter()
        .filter(|v| v[1].parse::<f64>().unwrap() >= t)
        .count();
      let events = obs
        .iter()
        .filter(|v| v[1].parse::<f64>().unwrap() == t && v[2] == "1")
        .count();
      assert_eq!(p["at_risk"], at_risk);
      assert_eq!(p["failures"], events);
    }
  }
  assert_eq!(n, 400);
  let csv = fs::read_to_string(&path).unwrap();
  assert_eq!(csv.lines().count(), 401);
  assert!(csv.lines().nth(1).unwrap().starts_with("1,10,0,0,0,0,"));
  let again = run(input);
  assert!(!again.status.success());
  assert_eq!(csv, fs::read_to_string(path).unwrap());
}

const INTERVALS: &str = include_str!("../examples/mma17p2kmextra/intervals.td");

#[test]
fn failure_intervals_split_initial_tied_and_trailing_censors() {
  let (out, csv) = run(INTERVALS, "--json");
  let log = events(&out);
  assert_eq!(log.len(), 12);
  assert_eq!(
    log[4]["data"]["tables"][0]["rows"]
      .as_array()
      .unwrap()
      .len(),
    5
  );
  let actual = log[10]["data"]["rows"].as_array().unwrap();
  assert_eq!(actual.len(), 2);
  let (out, text) = run(INTERVALS, "--text");
  assert!(out.status.success(), "{out:?}");
  assert_eq!(text, csv);
  let file = csv.unwrap();
  assert_eq!(file.lines().count(), 3);
  // The initial censor leaves before the first risk set. The tied
  // censor is still at risk at time 2. The last two censors leave S>0.
  let expected = [
    [1., 2., 5., 1., 1., 3., 0.2, 0.2, 0.8],
    [2., 3., 3., 1., 2., 0., 1. / 3., 8. / 15., 8. / 15.],
  ];
  for ((row, line), values) in actual.iter().zip(file.lines().skip(1)).zip(expected) {
    let cols: Vec<_> = line.split(',').collect();
    assert_eq!(cols.len(), 9);
    for (j, v) in values.into_iter().enumerate() {
      close(row[j].as_f64().unwrap(), v);
      close(cols[j].parse().unwrap(), v);
    }
  }
}

#[test]
fn failure_intervals_reject_bad_spells_and_protect_existing_exports() {
  for input in [
    "1,1,0\n2,2,0\n",
    "1,1,1\n2,2,2\n",
    "1,1,1\n1,2,0\n",
    "1,1,1\n2,0,0\n",
    "1,1,1\n2,,0\n",
    "1,1,1\n2,2,\n",
    INPUT,
  ] {
    let dir = TestDir::new();
    let prior = input == INPUT;
    let file = dir.path().join("failure_intervals.csv");
    if prior {
      fs::write(&file, "keep").unwrap();
    }
    let data = format!(
      "source_row,duration,failed\n{}",
      input.trim_start_matches("source_row,duration,failed\n")
    );
    fs::write(dir.path().join("censored.csv"), &data).unwrap();
    fs::write(dir.path().join("intervals.td"), INTERVALS).unwrap();
    let out = tabdat_bin()
      .current_dir(dir.path())
      .args(["--json", "-f", "intervals.td"])
      .output()
      .unwrap();
    assert!(!out.status.success(), "{out:?}");
    assert_eq!(
      fs::read_to_string(dir.path().join("censored.csv")).unwrap(),
      data
    );
    if prior {
      assert_eq!(fs::read_to_string(file).unwrap(), "keep");
    } else {
      assert!(!file.exists());
    }
  }
}
