mod common;

use common::{TestDir, tabdat_bin};
use serde_json::{Value, json};
use std::{fs, path::Path, process::Output};

const SCRIPT: &str = include_str!("../examples/mma23p1pannonlin/bootstrap_matrices.td");
const MODELS: [(&str, &str); 4] = [
  ("pooled_poisson", "poisbootse"),
  ("conditional_fe", "poisfebootse"),
  ("gamma_re", "poisrebootse"),
  ("exchangeable_gee", "poispabootse"),
];

// The expensive producers have individual workflow tests. Supply cheap,
// deterministic per-copy rows to their exact reporting tail so this test also
// distinguishes B−1 on replicate fits from a variance over the long draw file.
fn fixture() -> String {
  let mut prefix = "use source.csv\n".to_owned();
  let mut commands = SCRIPT.lines().filter_map(|line| line.strip_prefix("run "));
  for (i, (model, _)) in MODELS.iter().enumerate() {
    assert_eq!(commands.next().unwrap(), format!("{model}_bootstrap.td"));
    let slope = if i == 1 {
      "replicate_beta"
    } else {
      "replicate_slope"
    };
    let g = if i == 1 { 3 } else { 4 };
    let multiple = i + 1;
    prefix.push_str(&format!(
      "sql SELECT rep AS replicate,{g} AS firms_per_draw,rep*{multiple} AS {slope}, rep*(-{multiple}-10) AS replicate_intercept FROM range(1,501) r(rep) CROSS JOIN range({g}) t(pos) ORDER BY rep,pos into {model}_bootstrap_draws\n"
    ));
  }
  assert!(commands.next().is_none());
  prefix + &SCRIPT[SCRIPT.find("use pooled_poisson_bootstrap_draws").unwrap()..]
}

fn run(code: &str, mode: &str) -> Output {
  let d = TestDir::new();
  fs::write(d.path().join("source.csv"), "a\n1\n").unwrap();
  fs::write(d.path().join("report.td"), code).unwrap();
  tabdat_bin()
    .current_dir(d.path())
    .args([mode, "-f", "report.td"])
    .output()
    .unwrap()
}

#[test]
fn source_order_and_b_minus_one_spread_use_one_fit_per_replicate() {
  let out = run(&fixture(), "--json");
  assert!(
    out.status.success(),
    "{}",
    String::from_utf8_lossy(&out.stderr)
  );
  let records = String::from_utf8(out.stdout)
    .unwrap()
    .lines()
    .map(|line| serde_json::from_str::<Value>(line).unwrap())
    .collect::<Vec<_>>();
  assert_eq!(records.len(), 13);
  let unit = (500.0_f64 * 501.0 / 12.0).sqrt();
  for (i, (model, name)) in MODELS.iter().enumerate() {
    let active = &records[5 + 2 * i];
    assert_eq!(active["result_type"], "ActivateResult");
    assert_eq!(
      active["data"]["table_name"],
      format!("{model}_bootstrap_draws")
    );
    let matrix = &records[6 + 2 * i];
    assert_eq!(matrix["result_type"], "TableResult");
    let data = &matrix["data"];
    let headers = if i == 1 {
      json!(["matrix_name", "logr", "firms_per_draw", "replications"])
    } else {
      json!([
        "matrix_name",
        "logr",
        "_cons",
        "firms_per_draw",
        "replications"
      ])
    };
    assert_eq!(data["headers"], headers);
    assert_eq!(data["rows"].as_array().unwrap().len(), 1);
    let row = data["rows"][0].as_array().unwrap();
    assert_eq!(&row[0], name);
    assert!((row[1].as_f64().unwrap() - unit * (i + 1) as f64).abs() < 1e-10);
    if i != 1 {
      assert!((row[2].as_f64().unwrap() - unit * (i + 11) as f64).abs() < 1e-10);
    }
    assert_eq!(row[row.len() - 2], if i == 1 { 3 } else { 4 });
    assert_eq!(row[row.len() - 1], 500);
  }
  let text = run(&fixture(), "--text");
  assert!(
    text.status.success(),
    "{}",
    String::from_utf8_lossy(&text.stderr)
  );
  let rendered = String::from_utf8(text.stdout).unwrap();
  let rows = rendered
    .lines()
    .filter(|l| l.starts_with("\"pois"))
    .map(|s| s.split('\t').next().unwrap().trim_matches('"'))
    .collect::<Vec<_>>();
  assert_eq!(rows, MODELS.map(|(_, name)| name));
  assert!(!rendered.contains("nlsbootse"));
}

#[test]
fn missing_nonfinite_and_inconsistent_replicates_stop_the_display() {
  let code = fixture();
  for damaged in [
    code.replacen("range(1,501)", "range(1,500)", 1),
    code.replacen("rep*1 AS", "CASE WHEN rep=30 THEN NULL ELSE rep END AS", 1),
    code.replacen(
      "rep*1 AS",
      "CASE WHEN rep=30 THEN 'inf'::DOUBLE ELSE rep END AS",
      1,
    ),
    code.replacen("rep*1 AS", "rep+pos AS", 1),
    code.replacen("rep AS replicate", "rep+1 AS replicate", 1),
    code.replacen("4 AS firms_per_draw", "rep AS firms_per_draw", 1),
  ] {
    assert_ne!(damaged, code);
    let out = run(&damaged, "--json");
    assert!(!out.status.success());
    let stdout = String::from_utf8(out.stdout).unwrap();
    assert!(stdout.contains("ActivateResult"));
    assert!(!stdout.contains("TableResult"));
  }
}

#[test]
fn duplicate_firm_year_in_the_first_child_produces_no_exports() {
  let d = TestDir::new();
  fs::write(
    d.path().join("patents.csv"),
    "id,year,pat,logr\n1,1975,4,1.2\n1,1975,1,1.3\n",
  )
  .unwrap();
  let path =
    Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/mma23p1pannonlin/bootstrap_matrices.td");
  let out = tabdat_bin()
    .current_dir(d.path())
    .args(["--text", "-f"])
    .arg(path)
    .output()
    .unwrap();
  assert!(!out.status.success());
  let stderr = String::from_utf8(out.stderr).unwrap();
  assert!(stderr.contains("pooled_poisson_bootstrap.td"), "{stderr}");
  for (model, _) in MODELS {
    assert!(
      !d.path()
        .join(format!("{model}_bootstrap_draws.csv"))
        .exists()
    );
  }
}
