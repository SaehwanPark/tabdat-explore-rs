mod common;
use common::{TestDir, tabdat_bin};
use std::{fs, path::Path, process::Command};

const INPUT: &str =
  include_str!("../crates/tabdat-stats/tests/fixtures/cluster-quantile-bootstrap/inputs.csv");

#[test]
fn common_resampling_grid_matches_r_and_all_rendered_vertices() {
  let run = |mode: &str| {
    let dir = TestDir::new();
    fs::write(dir.path().join("inputs.csv"), INPUT).unwrap();
    fs::write(
      dir.path().join("grid.td"),
      include_str!("../examples/mma04p2qreg/bands_cluster.td"),
    )
    .unwrap();
    let output = tabdat_bin()
      .current_dir(dir.path())
      .args([mode, "-f", "grid.td"])
      .output()
      .unwrap();
    assert!(
      output.status.success(),
      "{:?}",
      String::from_utf8_lossy(&output.stderr)
    );
    if mode == "--json" {
      fs::write(dir.path().join("events"), output.stdout).unwrap();
      let root = Path::new(env!("CARGO_MANIFEST_DIR"));
      let audit = Command::new("python3")
        .current_dir(dir.path())
        .arg("-B")
        .arg(root.join("examples/mma04p2qreg/check_bands.py"))
        .arg("events")
        .arg(root.join("tests/fixtures/quantile-bands"))
        .output()
        .unwrap();
      assert!(audit.status.success(), "{audit:?}");
      let message = String::from_utf8(audit.stdout).unwrap();
      assert!(
        message.contains("54 comparisons, 51 SVG vertices, 80 group draw sizes"),
        "{message}"
      );
    } else {
      let text = String::from_utf8(output.stdout).unwrap();
      assert_eq!(text.matches("simultaneous 95% sup-t").count(), 2);
      assert_eq!(
        text
          .matches("Whole-cluster pairs on group (G = 20)")
          .count(),
        2
      );
      assert_eq!(text.matches("1.96 bootstrap SE").count(), 1);
    }
    ["iid.svg", "cluster.svg", "pointwise.svg"].map(|name| fs::read(dir.path().join(name)).unwrap())
  };
  assert_eq!(run("--json"), run("--text"));
}

#[test]
fn no_standardized_variation_means_no_file_or_later_output() {
  let d = TestDir::new();
  let mut csv = String::from("y,x\n");
  for i in 0..120 {
    csv.push_str(&format!("{},{}\n", 1 + 2 * i, i));
  }
  fs::write(d.path().join("exact.csv"), csv).unwrap();
  fs::write(d.path().join("fail.td"), "use exact.csv\nqregplot y x, coefficient(x) quantiles(.25 .75) seed(7) reps(40) simultaneous saving(\"grid.svg\") noopen\nexport later.csv\n").unwrap();
  let out = tabdat_bin()
    .current_dir(d.path())
    .args(["--json", "-f", "fail.td"])
    .output()
    .unwrap();
  assert!(!out.status.success());
  let err = String::from_utf8_lossy(&out.stderr);
  assert!(
    err.contains("fail.td:2") && err.contains("variation"),
    "{err}"
  );
  assert!(!d.path().join("grid.svg").exists());
  assert!(!d.path().join("later.csv").exists());
}
