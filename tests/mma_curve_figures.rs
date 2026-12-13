mod common;

use common::{TestDir, tabdat_bin};
use serde_json::Value;
use std::{fs, path::PathBuf, process::Output};

fn run(dir: &TestDir, name: &str, grid: &str, input: Option<&str>, json: bool) -> Output {
  let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("examples/mma-curves");
  let params = format!("{grid}_grid.csv");
  let dst = dir.path().join(&params);
  if let Some(csv) = input {
    fs::write(dst, csv).unwrap();
  } else {
    fs::copy(root.join(&params), dst).unwrap();
  }
  tabdat_bin()
    .current_dir(dir.path())
    .arg(if json { "--json" } else { "--text" })
    .arg("-f")
    .arg(root.join(format!("{name}.td")))
    .output()
    .unwrap()
}

#[test]
fn three_curve_workflows_render_all_series_and_export_exact_source_grid_order() {
  for (name, grid, n, series) in [
    ("kernels", "kernel", 251, vec![4, 4, 2]),
    ("mills", "cutoff", 100, vec![3]),
    ("weibull", "weibull", 800, vec![1, 1, 1, 1]),
  ] {
    let dir = TestDir::new();
    let output = run(&dir, name, grid, None, true);
    assert!(
      output.status.success(),
      "{}",
      String::from_utf8_lossy(&output.stderr)
    );
    let plots: Vec<_> = String::from_utf8(output.stdout)
      .unwrap()
      .lines()
      .map(|s| serde_json::from_str::<Value>(s).unwrap())
      .filter(|r| r["result_type"] == "LinePlotResult")
      .collect();
    assert_eq!(plots.len(), series.len());
    for (result, k) in plots.iter().zip(series) {
      assert_eq!(result["schema_version"], 1);
      let report = &result["data"];
      assert_eq!(report["candidate_rows"], n);
      assert_eq!(report["coordinate_precision"], "float64");
      assert_eq!(report["lines"].as_array().unwrap().len(), k);
      assert!(report.get("scatter").is_none() && report.get("jitter_y").is_none());
      for line in report["lines"].as_array().unwrap() {
        assert_eq!(line["point_count"], n);
        assert_eq!(line["omitted_rows"], 0);
      }
      let svg = fs::read_to_string(dir.path().join(report["path"].as_str().unwrap())).unwrap();
      assert_eq!(svg.matches("class=\"line-series\"").count(), k);
      assert!(svg.contains(&format!("height=\"{}\"", report["height"])));
      assert!(!svg.contains("scatter-point") && !svg.contains("NaN"));
      if name == "mills" {
        assert!(svg.contains("data-row-indices=\"99,98,97,"));
      }
    }
    let csv = fs::read_to_string(dir.path().join(format!("{grid}_curves.csv"))).unwrap();
    let rows = csv
      .lines()
      .skip(1)
      .map(|r| {
        r.split(',')
          .map(|x| x.parse::<f64>().unwrap())
          .collect::<Vec<_>>()
      })
      .collect::<Vec<_>>();
    assert_eq!(rows.len(), n);
    match name {
      "kernels" => {
        assert_eq!(rows[75][0], -1.);
        assert_eq!(rows[75][2], 0.);
        assert_eq!(rows[125][2], 0.5);
        assert!(rows[0][11] < 0. && rows[80][12] < 0.);
      }
      "mills" => {
        assert_eq!(rows[0][0], 1.96);
        assert_eq!(rows[99][0], -2.);
        assert!((rows[49][3] - std::f64::consts::FRAC_2_PI.sqrt()).abs() < 1e-13);
        assert!(rows.windows(2).all(|p| p[0][3] < p[1][3]));
      }
      _ => {
        assert!(
          rows
            .windows(2)
            .all(|p| p[0][1] > p[1][1] && p[0][3] < p[1][3])
        );
        for row in rows {
          assert!((row[2] - row[1] * row[3]).abs() < 1e-14);
          assert!((row[4] + row[1].ln()).abs() < 1e-13);
        }
      }
    }
  }
}

#[test]
fn invalid_curve_grids_fail_before_publishing_any_artifact() {
  for (name, grid, csv) in [
    ("kernels", "kernel", "spacing\n0.02\n0.02\n"),
    ("mills", "cutoff", "spacing\n1000\n"),
    ("weibull", "weibull", "spacing,shape,rate\n0.1,1.5,-0.01\n"),
    ("weibull", "weibull", "spacing,shape,rate\n0.1,30,10000\n"),
  ] {
    let dir = TestDir::new();
    let output = run(&dir, name, grid, Some(csv), false);
    assert!(!output.status.success());
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(
      error.contains(&format!("{name}.td:")) && error.contains("sql failed"),
      "{error}"
    );
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
  }
}

#[test]
fn readable_output_identifies_vertices_and_an_existing_plot_survives_a_failed_repeat() {
  let dir = TestDir::new();
  let output = run(&dir, "mills", "cutoff", None, false);
  assert!(output.status.success());
  let text = String::from_utf8(output.stdout).unwrap();
  assert!(text.contains("SVG line plot saved to figure_16_2.svg"));
  assert!(text.contains("mills   100 finite vertices, 0 omitted rows"));
  let dest = dir.path().join("figure_16_2.svg");
  fs::write(&dest, "previous").unwrap();
  assert!(!run(&dir, "mills", "cutoff", None, true).status.success());
  assert_eq!(fs::read_to_string(dest).unwrap(), "previous");
}
