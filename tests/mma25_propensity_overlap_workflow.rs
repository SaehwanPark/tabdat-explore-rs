mod common;

use common::{TestDir, tabdat_bin};
use serde_json::Value;
use std::{fs, path::PathBuf, process::Output};

fn run(dir: &TestDir, mode: &str) -> Output {
  run_example(dir, mode, "overlap.td")
}

fn run_example(dir: &TestDir, mode: &str, example: &str) -> Output {
  tabdat_bin()
    .current_dir(dir.path())
    .args([mode, "-f"])
    .arg(
      PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("examples/mma25p1treatment")
        .join(example),
    )
    .output()
    .unwrap()
}

fn input() -> String {
  let mut state = 0x7a6d_25c1_u64;
  let mut draw = || {
    state ^= state << 13;
    state ^= state >> 7;
    state ^= state << 17;
    state
  };
  let mut text = String::from("source_row,treat,age,educ,black,hisp,marr,re74,re75,re78\n");
  for i in 1..=500 {
    let treat = draw() % 2;
    let age = 20 + draw() % 36;
    let educ = 8 + draw() % 11;
    let black = draw() % 2;
    let hisp = draw() % 2;
    let marr = draw() % 2;
    let re74 = if draw() % 5 == 0 {
      0
    } else {
      100 + draw() % 40000
    };
    let re75 = draw() % 40000;
    let re78 = draw() % 50000;
    text.push_str(&format!(
      "{i},{treat},{age},{educ},{black},{hisp},{marr},{re74},{re75},{re78}\n"
    ));
  }
  text
}

#[test]
fn score_diagnostics_preserve_group_cells_and_export() {
  let dir = TestDir::new();
  fs::write(dir.path().join("nswpsid.csv"), input()).unwrap();
  let output = run(&dir, "--json");
  assert!(
    output.status.success(),
    "{}",
    String::from_utf8_lossy(&output.stderr)
  );
  let rows: Vec<Value> = String::from_utf8(output.stdout)
    .unwrap()
    .lines()
    .map(|s| serde_json::from_str(s).unwrap())
    .collect();
  let fit = rows
    .iter()
    .find(|v| v["result_type"] == "BinaryLogitResult")
    .unwrap();
  assert_eq!(fit["data"]["observation_count"], 500);
  let cells = rows
    .iter()
    .find(|v| {
      v["result_type"] == "TableResult"
        && v["data"]["headers"]
          .as_array()
          .unwrap()
          .iter()
          .any(|h| h == "u74black")
    })
    .unwrap();
  assert_eq!(cells["data"]["rows"].as_array().unwrap().len(), 20);
  let path = dir.path().join("propensity_scores.csv");
  let original = fs::read(&path).unwrap();
  assert!(!run(&dir, "--text").status.success());
  assert_eq!(fs::read(&path).unwrap(), original);
  fs::remove_file(&path).unwrap();
  let text = run(&dir, "--text");
  assert!(
    text.status.success(),
    "{}",
    String::from_utf8_lossy(&text.stderr)
  );
  assert_eq!(fs::read(&path).unwrap(), original);
}

#[test]
fn invalid_keys_binary_fields_and_rank_stop_before_export() {
  let data = input();
  let duplicate = data.replacen("\n2,", "\n1,", 1);
  let mut lines = data.lines();
  let header = lines.next().unwrap();
  let first = lines.next().unwrap();
  let mut fields: Vec<_> = first.split(',').collect();
  fields[1] = "2";
  let invalid = format!(
    "{header}\n{}\n{}\n",
    fields.join(","),
    lines.collect::<Vec<_>>().join("\n")
  );
  let mut constant = String::from("source_row,treat,age,educ,black,hisp,marr,re74,re75,re78\n");
  for i in 1..=30 {
    constant.push_str(&format!("{i},{},30,12,0,0,0,10,12,20\n", i % 2));
  }
  for input in [duplicate, invalid, constant] {
    let dir = TestDir::new();
    fs::write(dir.path().join("nswpsid.csv"), input).unwrap();
    assert!(!run(&dir, "--json").status.success());
    assert!(!dir.path().join("propensity_scores.csv").exists());
  }
}

fn earnings_data() -> String {
  let data = input();
  let mut lines = data.lines();
  let mut text = format!("{},u74_source,u75_source\n", lines.next().unwrap());
  for (i, line) in lines.enumerate() {
    let mut fields: Vec<_> = line.split(',').collect();
    if i % 4 == 0 {
      fields[8] = "0";
    }
    if i % 11 == 0 {
      fields[9] = "20000";
    }
    text.push_str(&format!(
      "{},{},{}\n",
      fields.join(","),
      u8::from(fields[8] == "0"),
      u8::from(fields[7] == "0")
    ));
  }
  text
}

#[test]
fn earnings_two_designs_preserve_people_and_only_clip_markers() {
  let data = earnings_data();
  let json = TestDir::new();
  let text = TestDir::new();
  for (dir, mode) in [(&json, "--json"), (&text, "--text")] {
    fs::write(dir.path().join("nswpsid.csv"), &data).unwrap();
    let output = run_example(dir, mode, "earnings.td");
    assert!(
      output.status.success(),
      "{}",
      String::from_utf8_lossy(&output.stderr)
    );
    if mode == "--json" {
      let rows: Vec<Value> = String::from_utf8(output.stdout)
        .unwrap()
        .lines()
        .map(|s| serde_json::from_str(s).unwrap())
        .collect();
      assert_eq!(rows.len(), 51);
      for (i, name) in [(8, "old_interaction"), (11, "fixed_interaction")] {
        let fit = &rows[i]["data"];
        assert_eq!(rows[i]["result_type"], "BinaryLogitResult");
        assert_eq!(fit["observation_count"], 500);
        assert_eq!(fit["predictors"].as_array().unwrap().last().unwrap(), name);
      }
      assert_eq!(rows[17]["result_type"], "TableResult");
      assert_eq!(rows[17]["data"]["rows"].as_array().unwrap().len(), 2);
    }
  }
  let artifact = |file: &str| {
    let output = fs::read_to_string(json.path().join(file)).unwrap();
    assert_eq!(output, fs::read_to_string(text.path().join(file)).unwrap());
    output
  };
  let groups = artifact("group_means.csv");
  assert_eq!(groups.lines().count(), 3);
  for line in groups.lines().skip(1) {
    let fields: Vec<_> = line.split(',').collect();
    assert_ne!(fields[8], fields[9]);
    assert_eq!(fields[8], fields[11]);
    assert_eq!(fields[9], fields[10]);
  }
  let support = artifact("support.csv");
  let people: Vec<Vec<_>> = support
    .lines()
    .skip(1)
    .map(|l| l.split(',').collect())
    .collect();
  assert_eq!(people.len(), 500);
  for (i, row) in people.iter().enumerate() {
    assert_eq!(row[0], (i + 1).to_string());
    assert_eq!((row[3], row[4]), (row[6], row[5]));
    for (score, low, high, flag) in [(7, 9, 10, 13), (8, 11, 12, 14)] {
      let x = |j: usize| row[j].parse::<f64>().unwrap();
      assert_eq!(row[flag] == "true", (x(low)..=x(high)).contains(&x(score)));
    }
  }
  for (coding, flag, score) in [("original", 13, 7), ("corrected", 14, 8)] {
    for (name, group) in [("treated", "1"), ("comparison", "0")] {
      let stem = format!("{coding}_{name}");
      let panel = artifact(&format!("{stem}.csv"));
      let svg = artifact(&format!("{stem}.svg"));
      let selected: Vec<_> = people
        .iter()
        .filter(|r| r[1] == group && r[flag] == "true")
        .collect();
      assert_eq!(panel.lines().count(), selected.len() + 1);
      let mut visible = 0;
      let mut boundary = 0;
      for (row, line) in selected.iter().zip(panel.lines().skip(1)) {
        let fields: Vec<_> = line.split(',').collect();
        assert_eq!(&fields[..3], &[row[0], row[score], row[2]]);
        let y = row[2].parse::<f64>().unwrap();
        if y < 20000.0 {
          assert_eq!(fields[3], row[2]);
          visible += 1;
        } else {
          assert_eq!(fields[3], "");
          boundary += usize::from(y == 20000.0);
        }
        assert!(fields[4].parse::<f64>().unwrap().is_finite());
      }
      assert!(boundary > 0 && visible > 0);
      assert_eq!(svg.matches("class=\"scatter-point\"").count(), visible);
      assert_eq!(svg.matches("class=\"line-series\"").count(), 1);
    }
  }
}

#[test]
fn earnings_reject_bad_source_before_exports_and_never_overwrite_a_chart() {
  let data = earnings_data();
  let mut lines = data.lines();
  let header = lines.next().unwrap();
  let first = lines.next().unwrap();
  let mut fields: Vec<_> = first.split(',').collect();
  fields[10] = "0";
  let invalid = format!(
    "{header}\n{}\n{}\n",
    fields.join(","),
    lines.collect::<Vec<_>>().join("\n")
  );
  let swapped = data.replacen(
    &format!("\n{first}\n{}", data.lines().nth(2).unwrap()),
    &format!("\n{}\n{first}", data.lines().nth(2).unwrap()),
    1,
  );
  for bad in [invalid, swapped] {
    let dir = TestDir::new();
    let file = dir.path().join("nswpsid.csv");
    fs::write(&file, &bad).unwrap();
    assert!(!run_example(&dir, "--json", "earnings.td").status.success());
    assert_eq!(fs::read_to_string(file).unwrap(), bad);
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
  }
  let dir = TestDir::new();
  fs::write(dir.path().join("nswpsid.csv"), data).unwrap();
  let path = dir.path().join("original_comparison.svg");
  fs::write(&path, "unchanged").unwrap();
  assert!(!run_example(&dir, "--text", "earnings.td").status.success());
  assert_eq!(fs::read_to_string(path).unwrap(), "unchanged");
  assert!(dir.path().join("support.csv").exists());
  assert!(!dir.path().join("original_comparison.csv").exists());
  assert!(!dir.path().join("corrected_treated.svg").exists());
}
