mod common;

use common::{TestDir, tabdat_bin};
use serde_json::Value;
use std::{fs, process::Output};

fn prepare() -> TestDir {
  let d = TestDir::new();
  let input = include_str!("fixtures/mma24_individual_gamma_re/input.csv");
  let mut data =
    "PHARVIS,lnhhinc,AGE,SEX,MARRIED,COMPED98,ILLDUM,INJDUM,ILLDAYS,ACTDAYS,HLTHINS,commune\n"
      .to_owned();
  for row in input.lines().skip(1) {
    // Drop the synthetic key. Source order and the position of the break
    // define the two samples. Convert the fixture's 1/2 coding to 0/1.
    let mut fields: Vec<_> = row.split(',').skip(1).collect();
    fields[3] = match fields[3] {
      "1" => "0",
      "2" => "1",
      "" => "",
      v => panic!("{v}"),
    };
    data.push_str(&fields.join(","));
    data.push('\n');
  }
  fs::write(d.path().join("input.csv"), data).unwrap();
  fs::write(
    d.path().join("individual_source.td"),
    include_str!("../examples/mma24p2poiscluster/individual_source.td")
      .replace("vietnam_ex2.dta", "input.csv"),
  )
  .unwrap();
  fs::write(
    d.path().join("visit_fits.td"),
    include_str!("../examples/mma24p2poiscluster/visit_fits.td"),
  )
  .unwrap();
  fs::write(
    d.path().join("visit_models.td"),
    include_str!("../examples/mma24p2poiscluster/visit_models.td"),
  )
  .unwrap();
  d
}

fn execute(d: &TestDir, mode: &str) -> Output {
  tabdat_bin()
    .current_dir(d.path())
    .args([mode, "-f", "visit_models.td"])
    .output()
    .unwrap()
}

#[test]
fn both_visit_samples_keep_physical_keys_and_distinguish_the_conditional_sample() {
  let mut runs = vec![];
  for mode in ["--json", "--text"] {
    let d = prepare();
    let out = execute(&d, mode);
    let stdout = String::from_utf8(out.stdout).unwrap();
    assert!(
      out.status.success(),
      "{}",
      String::from_utf8_lossy(&out.stderr)
    );
    let files = ["first_fitted.csv", "all_fitted.csv"]
      .map(|name| fs::read_to_string(d.path().join(name)).unwrap());
    for (file, n, dropped) in [(&files[0], 239, 14), (&files[1], 278, 17)] {
      let mut nulls = 0;
      assert_eq!(file.lines().count(), n + 1);
      for (k, row) in file.lines().skip(1).enumerate() {
        let f: Vec<_> = row.split(',').collect();
        assert_eq!(f.len(), 17);
        assert_eq!(
          f[0].parse::<usize>().unwrap(),
          if k < 239 { k + 1 } else { k + 2 }
        );
        assert_eq!(f[1], if k < 239 { "before" } else { "after" });
        assert!(f[14].parse::<f64>().unwrap() > 0. && f[16].parse::<f64>().unwrap() > 0.);
        nulls += usize::from(f[15].is_empty());
      }
      assert_eq!(nulls, dropped);
    }
    runs.push(files);
    if mode == "--text" {
      assert!(stdout.contains("conditional") && stdout.contains("gamma"));
      continue;
    }
    let r: Vec<Value> = stdout
      .lines()
      .map(|l| serde_json::from_str(l).unwrap())
      .collect();
    assert_eq!(r[21]["result_type"], "EstimateDropResult");
    for (pos, n, fe) in [(19, 239, 225), (37, 278, 261)] {
      let models = r[pos]["data"]["models"].as_array().unwrap();
      assert_eq!(models.len(), 5);
      for (m, name) in models
        .iter()
        .zip(["iid", "robust", "cluster", "conditional", "gamma"])
      {
        assert_eq!(m["name"], name);
        assert_eq!(
          m["observation_count"],
          if name == "conditional" { fe } else { n }
        );
      }
      assert_eq!(models[2]["cluster_count"], 48);
      assert_eq!(models[3]["coefficients"][0]["name"], "lnhhexp");
      assert_eq!(models[4]["coefficients"][11]["name"], "lnalpha");
      for j in 1..3 {
        assert_eq!(models[j]["log_likelihood"], models[0]["log_likelihood"]);
        assert_ne!(
          models[j]["covariance_matrix"],
          models[0]["covariance_matrix"]
        );
      }
    }
    assert_ne!(
      r[19]["data"]["models"][0]["coefficients"][0]["value"],
      r[37]["data"]["models"][0]["coefficients"][0]["value"]
    );
  }
  assert_eq!(runs[0], runs[1]);
}

#[test]
fn no_second_fit_if_the_first_sample_fails_or_the_export_exists() {
  for collision in [false, true] {
    let d = prepare();
    let file = d.path().join("first_fitted.csv");
    if collision {
      fs::write(&file, "keep").unwrap();
    } else {
      let path = d.path().join("input.csv");
      let rows = fs::read_to_string(&path).unwrap();
      let bad: Vec<_> = rows
        .lines()
        .enumerate()
        .map(|(i, row)| {
          if (1..240).contains(&i) {
            format!("0,{}", row.split_once(',').unwrap().1)
          } else {
            row.into()
          }
        })
        .collect();
      fs::write(path, bad.join("\n") + "\n").unwrap();
    }
    let out = execute(&d, "--json");
    assert!(!out.status.success());
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(text.contains("ScriptError") && !text.contains("EstimateDropResult"));
    assert_eq!(
      text.matches("EstimateTableResult").count(),
      usize::from(collision)
    );
    if collision {
      assert_eq!(fs::read_to_string(file).unwrap(), "keep");
    } else {
      assert!(!file.exists());
    }
    assert!(!d.path().join("all_fitted.csv").exists());
  }
}
