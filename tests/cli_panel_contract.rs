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
