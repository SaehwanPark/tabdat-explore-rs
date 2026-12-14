mod common;
use common::{TestDir, tabdat_bin};
use serde_json::Value;
use std::{collections::BTreeMap, fs, path::Path, process::Output};

const GAPS: [usize; 4] = [10, 1_000, 5_000, 10_000];
const TERMS: [&str; 3] = ["intercept", "x1missing", "x2missing"];

fn script(path: &Path, analysis: &str, data: &str) -> Output {
  fs::write(path.join("missing.csv"), data).unwrap();
  let file = format!(
    "{}/examples/mma27p1milinear/spacing_{analysis}.td",
    env!("CARGO_MANIFEST_DIR")
  );
  let output = tabdat_bin()
    .current_dir(path)
    .args(["--json", "-f", &file])
    .output()
    .unwrap();
  assert_eq!(fs::read_to_string(path.join("missing.csv")).unwrap(), data);
  output
}

fn sample() -> String {
  // Paired outcomes across the complete design prevent complete separation.
  let mut data = String::from("source_row,y,x1,x2\n");
  for i in (0..24).rev() {
    let x1 = if i == 1 || i == 4 {
      String::new()
    } else {
      (i / 6).to_string()
    };
    let x2 = if i == 1 || i == 9 {
      String::new()
    } else {
      (i / 2 % 3).to_string()
    };
    data.push_str(&format!("{},{},{x1},{x2}\n", i + 1, i % 2));
  }
  data
}

fn close(a: f64, b: f64) {
  // The data are small and well scaled. Allow for centering and summation order.
  assert!((a - b).abs() < 1e-12, "{a} != {b}");
}

#[test]
fn both_families_share_sweeps_and_pool_all_four_schedules() {
  let mut draws = BTreeMap::new();
  for family in ["ols", "logit"] {
    let dir = TestDir::new();
    let path = dir.path();
    let output = script(path, family, &sample());
    assert!(
      output.status.success(),
      "{}",
      String::from_utf8_lossy(&output.stdout)
    );
    let reports: Vec<Value> = String::from_utf8(output.stdout)
      .unwrap()
      .lines()
      .map(|row| serde_json::from_str(row).unwrap())
      .filter(|v: &Value| v["result_type"] == "GaussianImputationResult")
      .collect();
    assert_eq!(reports.len(), 4);
    let fits = fs::read_to_string(path.join("spacing_estimates.csv")).unwrap();
    let summary = fs::read_to_string(path.join("spacing_comparison.csv")).unwrap();
    let mut fits = fits.lines();
    let mut summary = summary.lines();
    assert_eq!(
      fits.next(),
      Some("spacing,imputation,sweep,parameter,estimate,standard_error")
    );
    assert_eq!(
      summary.next(),
      Some(
        "spacing,parameter,m,estimate,standard_error,within_variance,between_variance,total_variance,change_from_10"
      )
    );
    let mut baseline = [0.; 3];
    for (gap, event) in GAPS.into_iter().zip(reports) {
      let data = &event["data"];
      assert_eq!(data["analysis"], family);
      assert_eq!(data["thin"], gap);
      assert_eq!(data["sweeps"], 501 + 9 * gap);
      assert_eq!(data["complete_cases"], 21);
      assert_eq!(data["seed"], "1401");
      let completed = fs::read_to_string(path.join(format!("completed{gap}.csv"))).unwrap();
      let mut rows = completed.lines().skip(1);
      let mut estimates = TERMS.map(|_| Vec::with_capacity(10));
      let mut within = [0.; 3];
      for i in 0..10 {
        let sweep = 501 + i * gap;
        let mut draw = Vec::new();
        for id in 1..=24 {
          let (m, values) = rows.next().unwrap().split_once(',').unwrap();
          assert_eq!(m, (i + 1).to_string());
          let cells: Vec<_> = values.split(',').collect();
          assert_eq!(cells[0], id.to_string());
          assert_eq!(cells[1].parse::<f64>().unwrap(), f64::from((id - 1) % 2));
          if id != 2 && id != 5 {
            assert_eq!(cells[2].parse::<f64>().unwrap(), f64::from((id - 1) / 6));
          }
          if id != 2 && id != 10 {
            assert_eq!(
              cells[3].parse::<f64>().unwrap(),
              f64::from((id - 1) / 2 % 3)
            );
          }
          draw.push(values.to_owned());
        }
        if let Some(old) = draws.insert(sweep, draw.clone()) {
          assert_eq!(old, draw);
        }
        for (j, term) in TERMS.iter().enumerate() {
          let fields: Vec<_> = fits.next().unwrap().split(',').collect();
          assert_eq!(
            fields[..4],
            [
              gap.to_string(),
              (i + 1).to_string(),
              sweep.to_string(),
              term.to_string()
            ]
          );
          estimates[j].push(fields[4].parse::<f64>().unwrap());
          within[j] += fields[5].parse::<f64>().unwrap().powi(2) / 10.;
        }
      }
      assert!(rows.next().is_none());
      for (j, term) in TERMS.iter().enumerate() {
        let fields: Vec<_> = summary.next().unwrap().split(',').collect();
        assert_eq!(
          fields[..3],
          [gap.to_string(), term.to_string(), "10".to_string()]
        );
        assert_eq!(fields.len(), 9);
        let q = estimates[j].iter().sum::<f64>() / 10.;
        let b = estimates[j].iter().map(|x| (x - q).powi(2)).sum::<f64>() / 9.;
        let total = within[j] + 1.1 * b;
        if gap == 10 {
          baseline[j] = q;
        }
        for (field, expected) in
          fields[3..]
            .iter()
            .zip([q, total.sqrt(), within[j], b, total, q - baseline[j]])
        {
          close(field.parse().unwrap(), expected);
        }
        close(
          total,
          data["joint"]["total_covariance"][j][j].as_f64().unwrap(),
        );
        close(q, data["joint"]["pooled_estimates"][j].as_f64().unwrap());
      }
    }
    assert!(fits.next().is_none() && summary.next().is_none());
    assert_eq!(draws.len(), 32);
    assert_ne!(draws[&501], draws[&511]);
  }
}

#[test]
fn invalid_input_and_late_collisions_preserve_owners() {
  for (family, data) in [
    ("ols", format!("{}1,0,1,1\n", sample())),
    ("logit", sample().replace("1,0,0,0\n", "1,2,0,0\n")),
  ] {
    let dir = TestDir::new();
    assert!(!script(dir.path(), family, &data).status.success());
    assert!(!dir.path().join("completed10.csv").exists());
  }
  let dir = TestDir::new();
  let path = dir.path();
  let owner = path.join("completed1000.csv");
  fs::write(&owner, "keep").unwrap();
  assert!(!script(path, "ols", &sample()).status.success());
  assert_eq!(fs::read_to_string(owner).unwrap(), "keep");
  assert_eq!(
    fs::read_to_string(path.join("completed10.csv"))
      .unwrap()
      .lines()
      .count(),
    241
  );
  for name in [
    "completed5000.csv",
    "spacing_estimates.csv",
    "spacing_comparison.csv",
  ] {
    assert!(!path.join(name).exists());
  }
}
