mod common;
use common::{TestDir, tabdat_bin};
use serde_json::Value;
use std::{fs, process::Output};

const DATA: &str = include_str!("fixtures/psid_density/input.csv");
const EDUCATION: &str = concat!(
  env!("CARGO_MANIFEST_DIR"),
  "/examples/lowess-ties/education.td"
);
const PANEL: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/examples/lowess-ties/panel.td");
fn run(d: &TestDir, mode: &str, path: &str) -> Output {
  tabdat_bin()
    .current_dir(d.path())
    .args([mode, "-f", path])
    .output()
    .unwrap()
}
fn ok(out: Output) -> String {
  assert!(
    out.status.success(),
    "{}",
    String::from_utf8_lossy(&out.stderr)
  );
  String::from_utf8(out.stdout).unwrap()
}

#[test]
fn education_script_exports_the_same_sensitivity_and_geometry_in_both_modes() {
  let json = TestDir::new();
  let text = TestDir::new();
  for d in [&json, &text] {
    fs::write(d.path().join("psid.csv"), DATA).unwrap();
  }
  let report = ok(run(&json, "--json", EDUCATION));
  let fits: Vec<Value> = report
    .lines()
    .map(|s| serde_json::from_str::<Value>(s).unwrap())
    .filter(|x| x["result_type"] == "LowessResult")
    .collect();
  assert_eq!(fits.len(), 3);
  for (i, suffix) in ["08", "04", "01"].iter().enumerate() {
    let m = &fits[i]["data"];
    assert_eq!(m["observation_count"], 8);
    assert_eq!(m["tie_bounds"]["lower"], format!("lo{suffix}"));
    assert_eq!(m["tie_bounds"]["upper"], format!("hi{suffix}"));
    assert_eq!(m["tie_bounds"]["confidence_interval"], false);
  }
  let display = ok(run(&text, "--text", EDUCATION));
  assert_eq!(display.matches("Tie sensitivity at each X").count(), 3);
  for f in ["education_ties.csv", "education_ties.svg"] {
    assert_eq!(
      fs::read(json.path().join(f)).unwrap(),
      fs::read(text.path().join(f)).unwrap()
    );
  }
  let svg = fs::read_to_string(json.path().join("education_ties.svg")).unwrap();
  for label in ["Lowest fit", "Source order", "Highest fit"] {
    assert!(svg.contains(label));
  }
  let csv = fs::read_to_string(json.path().join("education_ties.csv")).unwrap();
  let mut tied = 0;
  for row in csv.lines().skip(1) {
    let fields: Vec<_> = row.split(',').map(|s| s.parse::<f64>().unwrap()).collect();
    // At span .1, k=0. Two rows with 17 years have hourly wages 40 and 5.
    assert_eq!(fields[19], fields[12]);
    if fields[4] == 17. {
      tied += 1;
      assert!((fields[20] - 5_f64.ln()).abs() < 1e-12);
      assert!((fields[21] - 40_f64.ln()).abs() < 1e-12);
    } else {
      assert_eq!(fields[20], fields[19]);
      assert_eq!(fields[21], fields[19]);
    }
  }
  assert_eq!(tied, 2);
  let fail = run(&json, "--json", EDUCATION);
  assert!(!fail.status.success());
  assert_eq!(
    fs::read_to_string(json.path().join("education_ties.csv")).unwrap(),
    csv
  );
  assert_eq!(
    fs::read_to_string(json.path().join("education_ties.svg")).unwrap(),
    svg
  );
}

#[test]
fn five_panels_publish_pointwise_ranges_and_reject_existing_output_names() {
  let specs = [
    ("pooled_figure", "lnhr,lnwg", "pooled"),
    ("between_figure", "mean_lnhr,mean_lnwg", "between"),
    ("within_figure", "within_lnhr,within_lnwg", "within"),
    ("fd_figure", "dlnhr,dlnwg", "fd"),
    ("figure_data", "lpat,logr", "patents"),
  ];
  let d = TestDir::new();
  for (input, xy, _) in specs {
    fs::write(
      d.path().join(format!("{input}.csv")),
      format!("{xy},figure_lowess\n1,1,1\n2,1,2\n3,1,3\n4,1,4\n5,1,5\n"),
    )
    .unwrap();
  }
  let log = ok(run(&d, "--json", PANEL));
  assert_eq!(log.matches("LowessResult").count(), 5);
  for (_, _, key) in specs {
    let data = fs::read_to_string(d.path().join(format!("{key}_ties.csv"))).unwrap();
    for row in data.lines().skip(1) {
      let x: Vec<_> = row.split(',').map(|s| s.parse::<f64>().unwrap()).collect();
      assert_eq!(x.len(), 6);
      assert_eq!(&x[4..], &[1.5, 4.5]);
    }
  }
  let bad = TestDir::new();
  fs::write(
    bad.path().join("pooled_figure.csv"),
    "lnhr,lnwg,HI08\n1,2,3\n4,5,6\n",
  )
  .unwrap();
  let fail = run(&bad, "--json", PANEL);
  assert!(!fail.status.success());
  let report = String::from_utf8(fail.stdout).unwrap();
  let last: Value = serde_json::from_str(report.lines().last().unwrap()).unwrap();
  assert_eq!(last["error"]["line"], 3);
  assert!(
    last["error"]["path"]
      .as_str()
      .unwrap()
      .ends_with("/panel.td")
  );
  assert!(!bad.path().join("pooled_ties.csv").exists());
}
