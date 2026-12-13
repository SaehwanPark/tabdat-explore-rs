mod common;
use common::{TestDir, tabdat_bin};
use serde_json::Value;
use std::{fs, path::PathBuf};

const INPUT: &str = include_str!("fixtures/mma21_reml_bootstrap/interior_inputs.csv");
const MATRICES: &str = "panel_bootstrap_matrices.csv";
const REFITS: &str = "panel_bootstrap_refits.csv";

fn run(dir: &TestDir, csv: &str) -> std::process::Output {
  fs::write(dir.path().join("MOM.csv"), csv).unwrap();
  tabdat_bin()
    .current_dir(dir.path())
    .args(["--json", "-f"])
    .arg(
      PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("examples/mma21p1panel/bootstrap_matrices.td"),
    )
    .output()
    .unwrap()
}

#[test]
fn six_mom_matrices_match_copied_person_refits_in_program_order() {
  // Frozen independent R values from bootstrap_matrices_reference.R on the
  // 16-person interior RE fixture. All panels use the same 8,000 copy keys.
  let expected = [
    ("polsbootse", 0.16967127792133824, 0.399035339047753),
    ("bebootse", 0.21299959340257765, 0.5004553612194047),
    ("febootse", 0.09321656701424699, 0.22552122303866143),
    ("fdiffbootse", 0.10003750309090205, 0.005507566977903382),
    ("reglsbootse", 0.085818284565387, 0.20670237527320404),
    ("remlebootse", 0.08497234449213416, 0.2049098938046198),
  ];
  let dir = TestDir::new();
  let out = run(&dir, INPUT);
  assert!(
    out.status.success(),
    "{}",
    String::from_utf8_lossy(&out.stderr)
  );
  let events: Vec<Value> = String::from_utf8(out.stdout)
    .unwrap()
    .lines()
    .map(|s| serde_json::from_str(s).unwrap())
    .collect();
  let report = &events[events.len() - 2]["data"];
  assert_eq!(
    report["headers"],
    serde_json::json!([
      "matrix_name",
      "slope_se",
      "intercept_se",
      "slope_name",
      "people_per_draw",
      "replications"
    ])
  );
  let rows = report["rows"].as_array().unwrap();
  assert_eq!(rows.len(), 6);
  let long = fs::read_to_string(dir.path().join(REFITS)).unwrap();
  let fits: Vec<_> = long.lines().skip(1).collect();
  assert_eq!(fits.len(), 3000);
  let csv = fs::read_to_string(dir.path().join(MATRICES)).unwrap();
  let lines: Vec<_> = csv.lines().skip(1).collect();
  assert_eq!(lines.len(), 6);
  for (i, (name, slope, intercept)) in expected.iter().copied().enumerate() {
    let row = &rows[i];
    assert_eq!(row[0], name);
    assert_eq!(row[3], if i == 3 { "dlnwg" } else { "lnwg" });
    assert_eq!((row[4].as_u64(), row[5].as_u64()), (Some(16), Some(500)));
    let mut columns = [Vec::new(), Vec::new()];
    for (r, line) in fits.iter().skip(i).step_by(6).enumerate() {
      let values: Vec<_> = line.split(',').collect();
      assert_eq!(values.len(), 6);
      assert_eq!(
        values[..4],
        [
          &(r + 1).to_string()[..],
          "16",
          &(i + 1).to_string()[..],
          name
        ]
      );
      for j in 0..2 {
        columns[j].push(values[j + 4].parse::<f64>().unwrap());
      }
    }
    let fields: Vec<_> = lines[i].split(',').collect();
    assert_eq!(fields[0], name);
    for (j, reference) in [slope, intercept].iter().enumerate() {
      let values = &columns[j];
      let mean = values.iter().sum::<f64>() / 500.0;
      let spread = (values.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / 499.0).sqrt();
      let reported = row[j + 1].as_f64().unwrap();
      assert!((reported - reference).abs() < 1e-10);
      assert!((reported - spread).abs() < 1e-12);
      assert!((reported - fields[j + 1].parse::<f64>().unwrap()).abs() < 1e-14);
    }
  }
}

#[test]
fn panel_bootstrap_does_not_publish_matrices_if_the_difference_slope_is_unidentified() {
  // Identical annual wage changes leave levels and within designs identified.
  let mut csv = String::from("source_row,lnhr,lnwg,kids,ageh,agesq,disab,id,year\n");
  for line in INPUT.lines().skip(1) {
    let mut fields: Vec<_> = line.split(',').collect();
    let id: f64 = fields[7].parse().unwrap();
    let year: f64 = fields[8].parse().unwrap();
    let wage = (1.0 + (id + year - 1979.0) / 16.0).to_string();
    fields[2] = &wage;
    csv.push_str(&fields.join(","));
    csv.push('\n');
  }
  let dir = TestDir::new();
  let out = run(&dir, &csv);
  assert!(!out.status.success());
  assert!(
    dir
      .path()
      .join("panel_re_ml_bootstrap_predictions.csv")
      .exists()
  );
  assert!(!dir.path().join(REFITS).exists());
  assert!(!dir.path().join(MATRICES).exists());
}
