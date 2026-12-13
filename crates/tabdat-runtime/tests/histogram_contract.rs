use std::{
  fs,
  path::PathBuf,
  sync::atomic::{AtomicU64, Ordering},
};

use tabdat_language::parse_command;
use tabdat_runtime::{ExecutionResult, RuntimeError, Session};

static NEXT: AtomicU64 = AtomicU64::new(0);

struct Fixture(PathBuf);

impl Fixture {
  fn new(input: &str) -> Self {
    let path = std::env::temp_dir().join(format!(
      "tabdat-histogram-runtime-{}-{}",
      std::process::id(),
      NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir(&path).unwrap();
    fs::write(path.join("data.csv"), input).unwrap();
    Self(path)
  }

  fn load(&self) -> Session {
    let mut session = Session::new();
    run(
      &mut session,
      &format!("use \"{}\"", self.0.join("data.csv").display()),
    );
    session
  }

  fn target(&self, name: &str) -> PathBuf {
    self.0.join("plots").join(name)
  }
}

impl Drop for Fixture {
  fn drop(&mut self) {
    let _ = fs::remove_dir_all(&self.0);
  }
}

fn run(session: &mut Session, text: &str) -> ExecutionResult {
  session.execute(parse_command(text).unwrap()).unwrap()
}

fn fail(session: &mut Session, text: &str) -> RuntimeError {
  session.execute(parse_command(text).unwrap()).unwrap_err()
}

fn close(actual: f64, expected: f64) {
  assert!(
    (actual - expected).abs() <= 1e-12 + 1e-10 * expected.abs(),
    "{actual:.17e} != {expected:.17e}"
  );
}

const BOUNDARY_DATA: &str = "id,x,y\n1,0,0\n2,1,1\n3,2,2\n4,3,3\n5,4,4\n6,5,5\n";

#[test]
fn density_histogram_reports_edges_counts_omissions_and_svg_schema() {
  let fixture = Fixture::new(BOUNDARY_DATA);
  let mut session = fixture.load();
  run(&mut session, "replace x = 0 / 0 if id == 5");
  run(&mut session, "replace x = 1 / 0 if id == 6");
  run(&mut session, "regress y x");
  let before = session.state();
  let signature = run(&mut session, "datasignature");
  let target = fixture.target("density.svg");

  let ExecutionResult::Histogram(result) = run(
    &mut session,
    &format!(
      "histogram x, bins=3 density saving(\"{}\") noopen",
      target.display()
    ),
  ) else {
    panic!("expected histogram artifact")
  };

  assert_eq!(result.path, target);
  assert_eq!(result.format, "svg");
  assert!(result.width > 0 && result.height > 0);
  assert_eq!(result.variable, "x");
  assert_eq!(result.candidate_rows, 6);
  assert_eq!(result.finite_rows, 4);
  assert_eq!(result.omitted_rows, 2);
  assert!(result.density);
  assert_eq!(result.bins.len(), 3);
  let expected = [(0.0, 1.0, 1, 0.25), (1.0, 2.0, 1, 0.25), (2.0, 3.0, 2, 0.5)];
  for (actual, (lower, upper, count, density)) in result.bins.iter().zip(expected) {
    close(actual.lower, lower);
    close(actual.upper, upper);
    assert_eq!(actual.count, count);
    close(actual.density, density);
  }

  let svg = fs::read_to_string(&target).unwrap();
  assert_eq!(svg.matches("class=\"histogram-bin\"").count(), 3);
  for index in 0..3 {
    assert!(svg.contains(&format!("data-bin-index=\"{index}\"")));
  }
  for attribute in ["data-count=", "data-lower=", "data-upper=", "data-density="] {
    assert!(svg.contains(attribute), "missing {attribute}");
  }
  assert_eq!(session.state(), before);
  assert_eq!(run(&mut session, "datasignature"), signature);
}

#[test]
fn default_histogram_uses_count_scale_and_exactly_ten_equal_width_bins() {
  let fixture = Fixture::new("x\n0\n1\n2\n");
  let mut session = fixture.load();
  let target = fixture.target("default.svg");

  let ExecutionResult::Histogram(result) = run(
    &mut session,
    &format!("histogram x, saving(\"{}\") noopen", target.display()),
  ) else {
    panic!("expected histogram artifact")
  };

  assert_eq!(result.candidate_rows, 3);
  assert_eq!(result.finite_rows, 3);
  assert_eq!(result.omitted_rows, 0);
  assert!(!result.density);
  assert_eq!(result.bins.len(), 10);
  assert_eq!(result.bins.iter().map(|bin| bin.count).sum::<usize>(), 3);
  close(result.bins.first().unwrap().lower, 0.0);
  close(result.bins.last().unwrap().upper, 2.0);
  for pair in result.bins.windows(2) {
    close(pair[0].upper, pair[1].lower);
    close(pair[0].upper - pair[0].lower, 0.2);
  }
}

#[test]
fn constant_histogram_is_padded_and_extreme_padding_fails_without_output() {
  let fixture = Fixture::new("x\n100\n100\n100\n");
  let mut session = fixture.load();
  let target = fixture.target("constant.svg");

  let ExecutionResult::Histogram(result) = run(
    &mut session,
    &format!(
      "histogram x, bins=2 saving(\"{}\") noopen",
      target.display()
    ),
  ) else {
    panic!("expected histogram artifact")
  };
  close(result.bins[0].lower, 95.0);
  close(result.bins[0].upper, 100.0);
  close(result.bins[1].lower, 100.0);
  close(result.bins[1].upper, 105.0);
  assert_eq!(result.bins[0].count, 0);
  assert_eq!(result.bins[1].count, 3);

  let extreme = Fixture::new("x\n1.7976931348623157e308\n");
  let mut extreme_session = extreme.load();
  let extreme_target = extreme.target("extreme.svg");
  let error = fail(
    &mut extreme_session,
    &format!(
      "histogram x, bins=2 saving(\"{}\") noopen",
      extreme_target.display()
    ),
  )
  .to_string();
  assert!(
    error.contains("range") || error.contains("edges"),
    "{error}"
  );
  assert!(!extreme_target.exists());
  assert!(!extreme_target.parent().unwrap().exists());
}

#[test]
fn histogram_configuration_schema_and_empty_sample_fail_atomically() {
  let fixture = Fixture::new(BOUNDARY_DATA);
  let mut session = fixture.load();
  let target = fixture.target("invalid.svg");
  let mut no_data = Session::new();
  assert_eq!(
    fail(
      &mut no_data,
      &format!("histogram x, saving(\"{}\") noopen", target.display()),
    ),
    RuntimeError::NoActiveDataset {
      command: "histogram"
    }
  );
  for command in [
    "histogram x",
    "histogram x, saving(\"/tmp/histogram-invalid.png\") noopen",
    &format!("histogram missing, saving(\"{}\") noopen", target.display()),
  ] {
    let error = fail(&mut session, command).to_string();
    assert!(!error.is_empty());
    assert!(!target.exists());
  }

  let string_fixture = Fixture::new("x,group\n1,A\n2,B\n");
  let mut string_session = string_fixture.load();
  let string_target = string_fixture.target("string.svg");
  let error = fail(
    &mut string_session,
    &format!(
      "histogram group, saving(\"{}\") noopen",
      string_target.display()
    ),
  )
  .to_string();
  assert!(error.contains("numeric"), "{error}");
  assert!(!string_target.exists());

  let empty_fixture = Fixture::new("x\n1\n2\n");
  let mut empty_session = empty_fixture.load();
  run(&mut empty_session, "replace x = null");
  let empty_target = empty_fixture.target("empty.svg");
  let error = fail(
    &mut empty_session,
    &format!("histogram x, saving(\"{}\") noopen", empty_target.display()),
  )
  .to_string();
  assert!(
    error.contains("finite") || error.contains("observation"),
    "{error}"
  );
  assert!(!empty_target.exists());
  assert!(!empty_target.parent().unwrap().exists());
}

#[test]
fn occupied_histogram_target_is_preserved_and_active_fit_data_remain_unchanged() {
  let fixture = Fixture::new(BOUNDARY_DATA);
  let mut session = fixture.load();
  run(&mut session, "regress y x");
  let target = fixture.target("occupied.svg");
  let command = format!(
    "histogram x, bins=3 saving(\"{}\") noopen",
    target.display()
  );
  run(&mut session, &command);
  fs::write(&target, "sentinel histogram\n").unwrap();
  let before = session.state();
  let signature = run(&mut session, "datasignature");

  let error = fail(&mut session, &command).to_string();
  assert!(error.contains("already exists"), "{error}");
  assert_eq!(fs::read_to_string(&target).unwrap(), "sentinel histogram\n");
  assert_eq!(session.state(), before);
  assert_eq!(run(&mut session, "datasignature"), signature);
}

#[test]
fn discrete_kernel_uses_all_finite_rows_preserves_fit_and_displays_holes() {
  let fixture =
    Fixture::new("id,x,y\n1,-2,1\n2,-2,2\n3,0,0\n4,1,4\n5,1,3\n6,1,2\n7,,8\n8,2,1\n9,3,0\n");
  let mut session = fixture.load();
  run(&mut session, "replace x = 0 / 0 if id == 8");
  run(&mut session, "replace x = 1 / 0 if id == 9");
  run(&mut session, r#"label variable x "Visits & <other>""#);
  run(&mut session, "regress y x");
  let before = session.state();
  let signature = run(&mut session, "datasignature");
  let path = fixture.target("discrete.svg");
  let text = format!(
    r#"histogram x, discrete kdensity saving("{}") noopen"#,
    path.display()
  );
  let ExecutionResult::Histogram(plot) = run(&mut session, &text) else {
    panic!("expected histogram")
  };
  assert!(plot.discrete && plot.density);
  assert_eq!(
    (plot.candidate_rows, plot.finite_rows, plot.omitted_rows),
    (9, 6, 3)
  );
  assert_eq!(plot.bins.len(), 4);
  for (i, count) in [2, 0, 1, 3].into_iter().enumerate() {
    let bin = &plot.bins[i];
    assert_eq!(bin.count, count);
    assert_eq!((bin.lower, bin.upper), (i as f64 - 2.5, i as f64 - 1.5));
    close(bin.density, count as f64 / 6.0);
  }
  let curve = plot.kernel_density.unwrap();
  close(curve.bandwidth, 0.9257810999843215);
  assert_eq!(curve.points.len(), 513);
  close(curve.points[64].density, 0.12478736373850749);
  assert_eq!(curve.points[320].x, 0.0);
  close(curve.points[320].density, 0.20730287013888007);
  let svg = fs::read_to_string(&path).unwrap();
  assert!(svg.contains("Visits &amp; &lt;other&gt;"));
  assert!(svg.contains("Value -1 · Count 0 · 0.0000%"));
  assert!(svg.contains("Value 1 · Count 3 · 50.0000%"));
  assert_eq!(svg.matches(r#"class="histogram-kdensity""#).count(), 1);
  assert!(
    fail(&mut session, &text)
      .to_string()
      .contains("already exists")
  );
  assert_eq!(fs::read_to_string(path).unwrap(), svg);
  assert_eq!(session.state(), before);
  assert_eq!(run(&mut session, "datasignature"), signature);
}

#[test]
fn continuous_kernel_uses_observations_independent_of_bar_count() {
  let fixture = Fixture::new("x\n-0.5\n0.1\n0.4\n2\n2\n4.5\n");
  let mut session = fixture.load();
  let mut curves = Vec::new();
  for bins in [1, 5] {
    let path = fixture.target(&format!("continuous-{bins}.svg"));
    let text = format!(
      r#"histogram x, bins={bins} density kdensity saving("{}") noopen"#,
      path.display()
    );
    let ExecutionResult::Histogram(plot) = run(&mut session, &text) else {
      panic!("expected histogram")
    };
    assert!(!plot.discrete && plot.density);
    assert_eq!(plot.bins.len(), bins);
    let curve = plot.kernel_density.unwrap();
    close(curve.bandwidth, 0.8508699351981608);
    close(curve.points[256].density, 0.1508152367825324);
    curves.push(curve);
  }
  assert_eq!(curves[0], curves[1]);
}

#[test]
fn discrete_and_kernel_guards_fail_before_publication() {
  for (data, options, message) in [
    ("x\n0\n0.5\n1\n", "discrete", "integer"),
    ("x\n0\n512\n", "discrete", "512"),
    ("x\n4503599627370496\n", "discrete", "2^52"),
    ("x\n9\n", "kdensity", "distinct"),
    ("x\n10\n10\n", "discrete kdensity", "distinct"),
    (
      "x\n0\n0\n0\n0.0000001\n0.0000001\n0.0000001\n1\n",
      "kdensity",
      "bandwidth",
    ),
  ] {
    let fixture = Fixture::new(data);
    let mut session = fixture.load();
    let before = session.state();
    let path = fixture.target("fail.svg");
    let text = format!(
      r#"histogram x, {options} saving("{}") noopen"#,
      path.display()
    );
    let error = fail(&mut session, &text).to_string();
    assert!(error.contains(message), "{error}");
    assert!(!path.parent().unwrap().exists());
    assert_eq!(session.state(), before);
  }

  let fixture = Fixture::new(BOUNDARY_DATA);
  let mut session = fixture.load();
  let path = fixture.target("fail.svg");
  run(
    &mut session,
    "sql SELECT CAST('1.0000000000000000001' AS DECIMAL(38,19)) AS x FROM active into exact",
  );
  let text = format!(
    r#"histogram x, discrete saving("{}") noopen"#,
    path.display()
  );
  assert!(fail(&mut session, &text).to_string().contains("integer"));
  run(
    &mut session,
    "sql SELECT range AS x FROM range(100001) into large_sample",
  );
  let text = format!(
    r#"histogram x, kdensity saving("{}") noopen"#,
    path.display()
  );
  assert!(fail(&mut session, &text).to_string().contains("100000"));
  assert!(!path.parent().unwrap().exists());
}

#[test]
fn discrete_count_accepts_one_level_and_the_inclusive_span_bound() {
  for (source, expected) in [("x\n100\n100\n", 1), ("x\n-256\n255\n", 512)] {
    let fixture = Fixture::new(source);
    let mut session = fixture.load();
    let path = fixture.target("count.svg");
    let text = format!(
      r#"histogram x, discrete saving("{}") noopen"#,
      path.display()
    );
    let ExecutionResult::Histogram(plot) = run(&mut session, &text) else {
      panic!("expected histogram");
    };
    assert!(plot.discrete && !plot.density && plot.kernel_density.is_none());
    assert_eq!(plot.bins.len(), expected);
    assert!(plot.bins.iter().all(|b| b.upper - b.lower == 1.0));
    assert_eq!(plot.bins.iter().map(|b| b.count).sum::<usize>(), 2);
  }
}
