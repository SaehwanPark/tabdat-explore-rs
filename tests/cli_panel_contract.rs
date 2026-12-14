mod common;
use common::{TestDir, tabdat_bin};
use serde_json::Value;
use std::fs;

#[test]
fn panel_cli_reports_equal_counts_separately_from_a_common_grid_and_retains_metadata() {
  let dir = TestDir::new();
  fs::write(
    dir.path().join("d.csv"),
    "firm,year,y,x\na,1,2,1\nb,1,4,5\na,3,3,4\nb,2,8,3\n",
  )
  .unwrap();
  fs::write(dir.path().join("panel.td"),"use d.csv\npanel\npanel firm year\npanel\nstatus\nxtdata y x, within\nxtdata x, between\nhead 4\npanel clear\npanel\n").unwrap();
  let run = |flag| {
    let output = tabdat_bin()
      .current_dir(dir.path())
      .args([flag, "-f", "panel.td"])
      .output()
      .unwrap();
    assert!(
      output.status.success(),
      "{} {}",
      String::from_utf8_lossy(&output.stdout),
      String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
  };
  let events: Vec<Value> = run("--json")
    .lines()
    .map(|s| serde_json::from_str(s).unwrap())
    .collect();
  assert_eq!(events.len(), 10);
  let keys = serde_json::json!({"id_variable":"firm","time_variable":"year"});
  for (i, action) in [
    (1, "report"),
    (2, "set"),
    (3, "report"),
    (8, "clear"),
    (9, "report"),
  ] {
    assert_eq!(events[i]["result_type"], "PanelResult");
    assert_eq!(events[i]["data"]["action"], action);
    assert_eq!(
      events[i]["data"]["metadata"],
      if matches!(i, 2 | 3) {
        keys.clone()
      } else {
        Value::Null
      }
    );
    assert_eq!(events[i]["data"]["summary"].is_object(), i == 3);
  }
  assert_eq!(
    events[3]["data"]["summary"],
    serde_json::json!({
      "observation_count":4,"entity_count":2,"time_count":3,
      "min_observations_per_entity":2,"max_observations_per_entity":2,
      "is_balanced":true,"common_time_grid":false,
    })
  );
  for e in &events[4..7] {
    assert_eq!(e["data"]["dataset"]["panel_metadata"], keys);
  }
  assert_eq!(events[5]["result_type"], "TransformResult");
  assert_eq!(
    events[5]["data"]["variables"],
    serde_json::json!(["y", "x"])
  );
  assert_eq!(events[6]["data"]["transform"], "between");
  assert_eq!(
    events[7]["data"]["rows"][0],
    serde_json::json!(["a", 1, 2, 1, -0.5, -1.5, 2.5])
  );
  let text = run("--text");
  for phrase in [
    "Panel set: id=firm, time=year",
    "Balanced: yes",
    "Common time grid: no",
    "Panel cleared",
    "Applied xtdata within transform: 4 rows, 6 columns",
    "Applied xtdata between transform: 4 rows, 7 columns",
  ] {
    assert!(text.contains(phrase), "{phrase}: {text}");
  }
}

#[test]
fn panel_cli_discovery_exposes_typed_options_and_current_declaration_behavior() {
  for name in ["panel", "xtdata", "xtreg", "xtabond"] {
    let read = |flag| {
      let out = tabdat_bin().args(["--json", flag, name]).output().unwrap();
      assert!(out.status.success());
      serde_json::from_slice::<Value>(&out.stdout).unwrap()["data"].clone()
    };
    let d = read("--describe-command");
    let h = read("--help-topic");
    let text = h["text"].as_str().unwrap();
    assert!(text.contains("panel "));
    if matches!(name, "panel" | "xtdata") {
      assert!(text.contains(d["syntax"].as_str().unwrap()));
      assert_eq!(d["arguments"][0]["required"], name == "xtdata");
    } else {
      for key in ["id", "time"] {
        let option = d["options"]
          .as_array()
          .unwrap()
          .iter()
          .find(|v| v["name"] == key)
          .unwrap();
        assert_eq!(option["required"], false);
      }
    }
  }
}

#[test]
fn exact_shift_cli_reports_distance_targets_and_gaps_in_both_modes() {
  let dir = TestDir::new();
  fs::write(
    dir.path().join("data.csv"),
    "id,t,y\nb,3,9\na,2,4\nb,1,7\na,1,3\n",
  )
  .unwrap();
  fs::write(dir.path().join("shifts.td"),"use data.csv\npanel id t\nxtdata y, lag(1)\nxtdata y, lead(2)\nxtdata y, diff(2)\nexport out.csv\n").unwrap();
  for mode in ["--json", "--text"] {
    let out = tabdat_bin()
      .current_dir(dir.path())
      .args([mode, "-f", "shifts.td"])
      .output()
      .unwrap();
    assert!(out.status.success(), "{out:?}");
    let body = String::from_utf8(out.stdout).unwrap();
    if mode == "--json" {
      let events = body
        .lines()
        .map(|s| serde_json::from_str::<Value>(s).unwrap())
        .collect::<Vec<_>>();
      assert_eq!(events.len(), 6);
      for (e, (op, k)) in events[2..5]
        .iter()
        .zip([("lag", 1), ("lead", 2), ("diff", 2)])
      {
        assert_eq!(e["result_type"], "TransformResult");
        let d = &e["data"];
        assert_eq!(d["transform"], op);
        assert_eq!(d["periods"], k);
        assert_eq!(d["targets"][0], format!("y_{op}{k}"));
        assert_eq!(d["dataset"]["panel_metadata"]["time_variable"], "t");
      }
    } else {
      for token in ["lag(1)", "lead(2)", "diff(2)"] {
        assert!(body.contains(token));
      }
    }
    let path = dir.path().join("out.csv");
    let contents = fs::read_to_string(&path).unwrap();
    let rows = contents.lines().collect::<Vec<_>>();
    assert_eq!(rows.len(), 5);
    assert_eq!(rows[0], "id,t,y,y_lag1,y_lead2,y_diff2");
    assert!(rows[1].starts_with("b,3,9,,,2"));
    assert_eq!(rows[2], "a,2,4,3,,");
    assert_eq!(rows[3], "b,1,7,,9,");
    assert_eq!(rows[4], "a,1,3,,,");
    fs::remove_file(path).unwrap();
  }
}
