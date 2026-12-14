mod common;
use common::{TestDir, tabdat_bin};
use serde_json::{Value, json};
use std::fs;

#[test]
fn bar_schema_and_help_explain_missing_and_publication() {
  let query = |flag| {
    let o = tabdat_bin().args(["--json", flag, "bar"]).output().unwrap();
    assert!(o.status.success());
    serde_json::from_slice::<Value>(&o.stdout).unwrap()["data"].clone()
  };
  let schema = query("--describe-command");
  assert_eq!(
    schema["options"],
    json!([
      {"name":"missing","required":false},
      {"name":"saving","required":true},
      {"name":"noopen","required":true}
    ])
  );
  let help = query("--help-topic");
  let text = help["text"].as_str().unwrap();
  for phrase in [
    schema["syntax"].as_str().unwrap(),
    "descending count",
    "<missing>",
    "60",
    "SQL NULL",
  ] {
    assert!(text.contains(phrase), "{phrase}");
  }
}

#[test]
fn bar_export_reports_the_native_order_and_stops_on_an_existing_destination() {
  let d = TestDir::new();
  fs::write(
    d.path().join("data.csv"),
    "count,detail\n10,a\n2,b\n,c\n,d\n,e\n",
  )
  .unwrap();
  let run = |format, path| {
    let script = format!("use data.csv\nbar count, missing saving(\"{path}\") noopen\nhead 1\n");
    fs::write(d.path().join("run.td"), script).unwrap();
    let output = tabdat_bin()
      .current_dir(d.path())
      .args([format, "-f", "run.td"])
      .output()
      .unwrap();
    (
      output.status.success(),
      String::from_utf8(output.stdout).unwrap(),
    )
  };
  let (ok, raw) = run("--json", "bar.svg");
  assert!(ok, "{raw}");
  let lines = raw
    .lines()
    .map(|v| serde_json::from_str::<Value>(v).unwrap())
    .collect::<Vec<_>>();
  assert_eq!(lines.len(), 3);
  assert_eq!(lines[1]["result_type"], "BarPlotResult");
  assert_eq!(
    lines[1]["data"],
    json!({
      "path":"bar.svg","format":"svg","width":1008,"height":305,
      "variable":"count","variable_label":"count","candidate_rows":5,
      "include_missing":true,"plotted_rows":5,"omitted_rows":0,"categories":[
        {"value":"2","count":1,"label":"2"},{"value":"10","count":1,"label":"10"},
        {"value":null,"count":3,"label":"<missing>"}
      ]
    })
  );
  let svg = fs::read(d.path().join("bar.svg")).unwrap();
  let (ok, text) = run("--text", "another.svg");
  assert!(ok, "{text}");
  assert!(
    text.contains("Saved bar chart of count to another.svg (3 categories, 5 plotted, 0 omitted)")
  );
  assert_eq!(svg, fs::read(d.path().join("another.svg")).unwrap());
  let (ok, failed) = run("--json", "bar.svg");
  assert!(!ok);
  assert!(
    failed.contains("could not publish SVG bar.svg") && !failed.contains("scatter"),
    "{failed}"
  );
  assert!(!failed.contains("HeadResult") && !failed.contains("BarPlotResult"));
  assert_eq!(svg, fs::read(d.path().join("bar.svg")).unwrap());
}
