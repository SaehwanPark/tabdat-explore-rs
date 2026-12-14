use std::{fs, path::PathBuf};
use tabdat_domain::{BayesPlotKind, CellValue, EstimationState, ExecutionResult};
use tabdat_language::{Command, parse_command};
use tabdat_runtime::Session;

fn run(s: &mut Session, line: &str) -> ExecutionResult {
  let c = parse_command(line).unwrap_or_else(|e| panic!("{line} {e}"));
  s.execute(c).unwrap_or_else(|e| panic!("{line} {e}"))
}
fn error(s: &mut Session, line: &str) -> String {
  s.execute(parse_command(line).unwrap())
    .unwrap_err()
    .to_string()
}
struct Temp(PathBuf);
impl Temp {
  fn new() -> Self {
    let path = std::env::temp_dir().join(format!(
      "tabdat-bayesplot-{}-{}",
      std::process::id(),
      std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos()
    ));
    fs::create_dir(&path).unwrap();
    Temp(path)
  }
  fn command(&self, kind: &str, name: &str) -> String {
    format!(
      "bayesplot {kind}, saving(\"{}\") noopen",
      self.0.join(name).display()
    )
  }
}
impl Drop for Temp {
  fn drop(&mut self) {
    let _ = fs::remove_dir_all(&self.0);
  }
}
fn loaded() -> Session {
  let mut s = Session::new();
  run(
    &mut s,
    &format!(
      "use \"{}/../tabdat-stats/tests/fixtures/bayesian_ridge/inputs.csv\"",
      env!("CARGO_MANIFEST_DIR")
    ),
  );
  s
}

#[test]
fn bayesplot_needs_chains_an_explicit_svg_destination_and_noopen() {
  let mut s = Session::new();
  let Command::BayesPlot { command } = parse_command("bayesplot trace").unwrap() else {
    panic!()
  };
  assert_eq!(command.kind, BayesPlotKind::Trace);
  assert!(command.saving.is_none() && command.open_artifact);
  assert!(error(&mut s, "bayesplot trace").contains("prior"));
  let dir = Temp::new();
  let mut s = loaded();
  run(&mut s, "bayes linear y x");
  assert!(error(&mut s, &dir.command("trace", "none.svg")).contains("prior"));
  run(&mut s, "bayes, draws(30) chains(1) tune(10): regress y x");
  let before = s.state();
  for line in [
    "bayesplot trace".into(),
    "bayesplot density, noopen".into(),
    format!(
      "bayesplot density, saving(\"{}\")",
      dir.0.join("opened.svg").display()
    ),
    dir.command("density", "out.png"),
  ] {
    error(&mut s, &line);
    assert_eq!(s.state(), before);
  }
  assert_eq!(fs::read_dir(&dir.0).unwrap().count(), 0);
  let raw = dir.0.join("existing.svg");
  fs::write(&raw, b"keep").unwrap();
  let occupied = error(&mut s, &dir.command("trace", "existing.svg"));
  assert!(
    occupied.contains("could not publish SVG")
      && occupied.contains("existing.svg")
      && !occupied.contains("scatter")
  );
  assert_eq!(fs::read(raw).unwrap(), b"keep");
  assert_eq!(s.state(), before);
  assert_eq!(fs::read_dir(&dir.0).unwrap().count(), 1);
}

#[test]
fn trace_histogram_and_lags_use_original_chains_after_current_columns_change() {
  let d = Temp::new();
  let mut s = loaded();
  run(&mut s, "regress y x");
  run(&mut s, "estimates store saved");
  run(
    &mut s,
    "bayes, draws(20) chains(2) thin(2) seed(1209) burnin(20): regress y x",
  );
  run(&mut s, "drop y");
  run(&mut s, "replace x = 99");
  let before = s.state();
  let Some(EstimationState::BayesMcmcFit(fit)) = &before.estimation else {
    panic!()
  };
  for kind in ["trace", "density", "autocorrelation"] {
    let output = format!("nested/{kind}.svg");
    let ExecutionResult::BayesPlot(r) = run(&mut s, &d.command(kind, &output)) else {
      panic!()
    };
    assert_eq!(r.path, d.0.join(&output));
    assert_eq!(r.kind.as_str(), kind);
    assert_eq!(r.parameters, ["Intercept", "x", "sigma"]);
    assert_eq!((r.chains, r.draws, r.thin, r.seed), (2, 20, 2, 1209));
    assert_eq!(r.max_lag, (kind == "autocorrelation").then_some(19));
    assert_eq!(r.bins, (kind == "density").then_some(20));
    let svg = fs::read_to_string(&r.path).unwrap();
    assert_eq!(svg.matches("class=\"panel\"").count(), 3);
    if kind == "trace" {
      assert_eq!(svg.matches("class=\"chain\"").count(), 6);
      let values = svg
        .split("data-values=\"")
        .skip(1)
        .map(|part| {
          part
            .split('"')
            .next()
            .unwrap()
            .split(',')
            .map(|v| v.parse::<f64>().unwrap())
            .collect::<Vec<_>>()
        })
        .collect::<Vec<_>>();
      for (i, series) in values.iter().enumerate() {
        assert_eq!(
          *series,
          fit.samples[i % 2]
            .iter()
            .map(|v| v[i / 2])
            .collect::<Vec<_>>()
        );
      }
    }
    assert_eq!(s.state(), before);
  }
  let ExecutionResult::Head(t) = run(&mut s, "head 1") else {
    panic!()
  };
  assert!(matches!(
    t.rows[0][0],
    CellValue::Float(99.) | CellValue::SignedInteger(99)
  ));
}

#[test]
fn logit_plot_escapes_parameter_names_and_omits_sigma() {
  let mut s = loaded();
  let d = Temp::new();
  run(
    &mut s,
    r#"sql """SELECT u,x AS "income & <age>" FROM active""" into choice"#,
  );
  run(
    &mut s,
    "bayes, draws(12) chains(1) tune(10): logit u `income & <age>`, noconstant",
  );
  let ExecutionResult::BayesPlot(r) = run(&mut s, &d.command("density", "plot.svg")) else {
    panic!()
  };
  assert_eq!(r.parameters, ["income & <age>"]);
  let svg = fs::read_to_string(&r.path).unwrap();
  assert_eq!(r.bins, Some(6));
  assert_eq!(svg.matches("class=\"bin\"").count(), 6);
  assert!(svg.contains("income &amp; &lt;age&gt;") && !svg.contains("<age>"));
  assert!(svg.contains("NA"));
}
