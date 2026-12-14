mod common;
use common::{TestDir, tabdat_bin};
use serde_json::Value;
use std::{fs, process::Output};

const DURATION: &str = include_str!("../examples/mma17p4duration/graphs.td");
const STRIKES: &str = include_str!("../examples/mma17p1km/graphs.td");

fn run(dir: &TestDir, script: &str, mode: &str) -> Output {
  fs::write(
    dir.path().join("duration.csv"),
    include_str!("fixtures/duration_exponential/input.csv"),
  )
  .unwrap();
  fs::write(
    dir.path().join("strikes.csv"),
    "source_row,dur,gdp\n1,4,0\n2,2,1\n3,2,1\n",
  )
  .unwrap();
  fs::write(dir.path().join("run.td"), script).unwrap();
  tabdat_bin()
    .current_dir(dir.path())
    .args([mode, "-f", "run.td"])
    .output()
    .unwrap()
}
fn events(out: &Output) -> Vec<Value> {
  assert!(out.status.success(), "{out:?}");
  String::from_utf8_lossy(&out.stdout)
    .lines()
    .map(|l| serde_json::from_str(l).unwrap())
    .collect()
}
fn points<'a>(svg: &'a str, class: &str) -> Vec<&'a str> {
  svg
    .split(&format!("class=\"{class}\""))
    .nth(1)
    .unwrap()
    .split("points=\"")
    .nth(1)
    .unwrap()
    .split('"')
    .next()
    .unwrap()
    .split_ascii_whitespace()
    .collect()
}

#[test]
fn both_source_scripts_export_the_same_bands_and_curves_in_both_modes() {
  let dir = TestDir::new();
  let text = TestDir::new();
  for script in [DURATION, STRIKES] {
    let log = events(&run(&dir, script, "--json"));
    let out = run(&text, script, "--text");
    assert!(out.status.success(), "{out:?}");
    let body = String::from_utf8_lossy(&out.stdout);
    for needle in [
      "At risk at 0+",
      "Kaplan-Meier survival",
      "Nelson-Aalen cumulative hazard",
      "95% pointwise",
      "Saved SVG",
      "───",
      "· marks pointwise limits",
    ] {
      assert!(body.contains(needle), "{needle}\n{body}");
    }
    assert_eq!(log.len(), if script == DURATION { 7 } else { 5 });
    for e in &log[3..] {
      assert_eq!(e["result_type"], "StsGraphResult");
      let d = &e["data"];
      let file = d["path"].as_str().unwrap();
      assert_eq!(d["format"], "svg");
      let grouped = file.ends_with("_ui.svg");
      let n = if grouped { 2 } else { 1 };
      assert_eq!(d["confidence"], !grouped);
      assert_eq!(d["groups"].as_array().unwrap().len(), n);
      assert_eq!(d["width"], 1024);
      assert_eq!(d["height"], 578 + 30 * n);
      let svg = fs::read_to_string(dir.path().join(file)).unwrap();
      assert_eq!(svg, fs::read_to_string(text.path().join(file)).unwrap());
      assert_eq!(svg.matches("class=\"estimate\"").count(), n);
      assert_eq!(
        svg.matches("class=\"confidence\"").count(),
        usize::from(!grouped)
      );
      assert_eq!(
        svg.matches("class=\"risk\"").count(),
        n * d["times"].as_array().unwrap().len()
      );
      if grouped {
        assert!(svg.contains("ui = 0") && svg.contains("ui = 1"));
        assert!(body.contains("━━━ ui = 1"));
      }
      if file == "strikes_survival.svg" {
        // Two of three fail halfway, then the last survivor fails. The final
        // drop to zero has no defined Greenwood limits.
        assert_eq!(
          points(&svg, "estimate"),
          [
            "201.00000,123.00000",
            "583.50000,123.00000",
            "583.50000,345.00000",
            "966.00000,345.00000",
            "966.00000,456.00000"
          ]
        );
        assert_eq!(points(&svg, "lower").len(), 4);
        assert_eq!(points(&svg, "upper").len(), 4);
        assert_eq!(points(&svg, "confidence").len(), 8);
        assert_eq!(
          d["groups"][0]["at_risk"],
          serde_json::json!([3, 3, 3, 1, 1])
        );
        assert!(d["estimates"]["tables"][0]["rows"][1]["lower"].is_null());
      }
    }
  }
}

#[test]
fn terminal_only_and_escaped_custom_svg_keep_metadata_and_stop_on_collision() {
  let dir = TestDir::new();
  let base = "use strikes.csv\nstset dur\n";
  let out = run(
    &dir,
    &format!("{base}sts graph, cna\nsts graph, gwood\n"),
    "--json",
  );
  let log = events(&out);
  for e in &log[2..] {
    let d = &e["data"];
    assert_eq!(d["format"], "terminal");
    assert!(d["path"].is_null());
    assert_eq!(d["width"], 61);
    assert_eq!(d["height"], 13);
  }
  assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 3);
  let custom = format!(
    r#"{base}sts graph, failure ci level(90) title("A<&>B") xtitle("Days & nights") ytitle("P(T < t)") saving("out/my chart.svg") noopen"#
  );
  let log = events(&run(&dir, &custom, "--json"));
  let d = &log[2]["data"];
  assert_eq!(d["title"], "A<&>B");
  assert_eq!(d["estimates"]["curve"], "failure");
  assert_eq!(d["estimates"]["level"], 90.);
  let path = dir.path().join("out/my chart.svg");
  let svg = fs::read_to_string(&path).unwrap();
  for s in [
    "A&lt;&amp;&gt;B",
    "Days &amp; nights",
    "P(T &lt; t)",
    "90% pointwise log-log limits",
  ] {
    assert!(svg.contains(s), "{s}");
  }
  assert_eq!(
    points(&svg, "estimate").last().copied(),
    Some("966.00000,123.00000")
  );
  for step in [
    custom,
    format!("{base}sts graph, saving(\"a.txt\") noopen"),
    format!(
      "{base}sts graph, title(\"{}\") saving(\"bad.svg\") noopen",
      "x".repeat(57)
    ),
  ] {
    let out = run(&dir, &format!("{step}\nexport later.csv\n"), "--json");
    assert!(!out.status.success(), "{step}");
    assert_eq!(fs::read_to_string(&path).unwrap(), svg);
    for p in ["later.csv", "bad.svg", "a.txt"] {
      assert!(!dir.path().join(p).exists());
    }
  }
}
#[test]
fn graph_discovery_includes_legacy_options_and_file_controls() {
  let out = tabdat_bin()
    .args(["--json", "--describe-command", "sts"])
    .output()
    .unwrap();
  let log = events(&out);
  let d = &log[0]["data"];
  assert!(d["syntax"].as_str().unwrap().contains("sts graph"));
  let help = tabdat_bin()
    .args(["--json", "--help-topic", "sts"])
    .output()
    .unwrap();
  assert!(help.status.success());
  for key in ["ci", "gwood", "cna", "xtitle", "ytitle", "saving", "noopen"] {
    assert!(
      d["options"]
        .as_array()
        .unwrap()
        .iter()
        .any(|v| v["name"] == key)
    );
    assert!(String::from_utf8_lossy(&help.stdout).contains(key));
  }
}
