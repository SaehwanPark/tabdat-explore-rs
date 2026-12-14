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

fn run_conditional_means(dir: &TestDir, seed: &str, json: bool) -> Output {
  let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("examples/mma16p1tobit");
  fs::write(dir.path().join("mma16_seed.csv"), seed).unwrap();
  tabdat_bin()
    .current_dir(dir.path())
    .arg(if json { "--json" } else { "--text" })
    .arg("-f")
    .arg(root.join("figure.td"))
    .output()
    .unwrap()
}

#[test]
fn generated_conditional_means_keep_input_precision_selection_and_all_three_curves() {
  let seed = include_str!("../examples/mma16p1tobit/mma16_seed.csv");
  let mut files = None;
  for json in [true, false] {
    let d = TestDir::new();
    let result = run_conditional_means(&d, seed, json);
    assert!(
      result.status.success(),
      "{}",
      String::from_utf8_lossy(&result.stderr)
    );
    let text = String::from_utf8(result.stdout).unwrap();
    assert_eq!(
      fs::read_to_string(d.path().join("mma16_seed.csv")).unwrap(),
      seed
    );
    let csv = fs::read_to_string(d.path().join("mma16_conditional_means.csv")).unwrap();
    let svg = fs::read_to_string(d.path().join("figure_16_1.svg")).unwrap();
    if !json {
      assert!(text.contains("figure_16_1.svg"));
      assert_eq!(files, Some((csv, svg)));
      continue;
    }
    let events = text
      .lines()
      .map(|line| serde_json::from_str::<Value>(line).unwrap())
      .collect::<Vec<_>>();
    assert_eq!(events.len(), 16);
    let summary = events[8]["data"]["rows"].as_array().unwrap();
    assert_eq!(summary.len(), 13);
    for row in summary {
      assert_eq!(
        row["count"],
        if row["variable"] == "ytrunc" {
          130
        } else {
          200
        }
      );
    }
    let lines = events[14]["data"]["lines"].as_array().unwrap();
    assert_eq!(lines.len(), 3);
    for (line, variable) in lines.iter().zip(["eytrunc", "eycens", "xb"]) {
      assert_eq!(line["variable"], variable);
      assert_eq!(line["point_count"], 200);
    }
    let data = csv.lines().skip(1).collect::<Vec<_>>();
    assert_eq!(data.len(), 200);
    assert!(data[0].starts_with("1,-962.232177734375,2.6984894275665283,"));
    assert_eq!(svg.matches("class=\"scatter-point\"").count(), 200);
    assert_eq!(svg.matches("class=\"line-series\"").count(), 3);
    let mut censored = 0;
    for (i, line) in data.iter().enumerate() {
      let fields = line.split(',').collect::<Vec<_>>();
      assert_eq!(fields.len(), 14);
      let num = |j: usize| fields[j].parse::<f64>().unwrap();
      assert_eq!(num(0), (i + 1) as f64);
      assert_eq!(num(5), num(3).max(0.0));
      if num(6) == 0.0 {
        assert_eq!(fields[4], "");
        censored += 1;
      } else {
        assert_eq!(num(4), num(3));
      }
      assert!(num(12) > num(13) && num(13) > num(7).max(0.0));
    }
    assert_eq!(censored, 70);
    files = Some((csv, svg));
  }
}

#[test]
fn conditional_means_require_the_source_seed_and_protect_existing_plots() {
  for seed in ["seed\n10102\n", "seed\n10101\n10101\n", "seed\n10101.125\n"] {
    let d = TestDir::new();
    let output = run_conditional_means(&d, seed, true);
    assert!(!output.status.success());
    let events = String::from_utf8(output.stdout)
      .unwrap()
      .lines()
      .map(|s| serde_json::from_str::<Value>(s).unwrap())
      .collect::<Vec<_>>();
    assert_eq!(events.len(), 2);
    let error = &events[1]["error"];
    assert_eq!(error["type"], "ScriptError");
    assert!(error["path"].as_str().unwrap().ends_with("simulation.td"));
    assert_eq!(error["line"], 3);
    assert_eq!(error["message"], "sql failed");
    for file in ["figure_16_1.svg", "mma16_conditional_means.csv"] {
      assert!(!d.path().join(file).exists());
    }
  }
  let d = TestDir::new();
  let svg = d.path().join("figure_16_1.svg");
  fs::write(&svg, "existing").unwrap();
  let output = run_conditional_means(&d, "seed\n10101\n", true);
  assert!(!output.status.success());
  assert_eq!(fs::read_to_string(svg).unwrap(), "existing");
  assert!(!d.path().join("mma16_conditional_means.csv").exists());
}
