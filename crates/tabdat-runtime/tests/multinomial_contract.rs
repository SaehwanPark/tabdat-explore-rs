use std::{
  fmt::Write,
  fs,
  path::PathBuf,
  sync::atomic::{AtomicU64, Ordering},
};
use tabdat_domain::{CellValue, EstimationFamily, ExecutionResult};
use tabdat_language::parse_command;
use tabdat_runtime::{RuntimeError, Session};
static NEXT: AtomicU64 = AtomicU64::new(0);
struct Fixture(PathBuf);
impl Fixture {
  fn new() -> Self {
    let path = std::env::temp_dir().join(format!(
      "tabdat-multinomial-{}-{}",
      std::process::id(),
      NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir(&path).unwrap();
    let mut csv = String::from("id,choice,x\n0,,0\n");
    let mut id = 1;
    for (g, counts) in [[1, 1, 6], [2, 4, 6], [4, 16, 6]].iter().enumerate() {
      for (category, &count) in counts.iter().enumerate() {
        for _ in 0..count {
          writeln!(csv, "{id},{},{}", category + 1, g as i32 - 1).unwrap();
          id += 1;
        }
      }
    }
    csv.push_str("47,2.5,\n48,1,NaN\n49,Inf,0\n");
    fs::write(path.join("data.csv"), csv).unwrap();
    Self(path)
  }
  fn load(&self) -> Session {
    let mut s = Session::new();
    run(
      &mut s,
      &format!("use {}", self.0.join("data.csv").display()),
    );
    s
  }
}
impl Drop for Fixture {
  fn drop(&mut self) {
    let _ = fs::remove_dir_all(&self.0);
  }
}
fn run(s: &mut Session, text: &str) -> ExecutionResult {
  s.execute(parse_command(text).unwrap()).unwrap()
}
fn fail(s: &mut Session, text: &str) -> RuntimeError {
  s.execute(parse_command(text).unwrap()).unwrap_err()
}
fn rows(s: &mut Session) -> Vec<Vec<CellValue>> {
  let ExecutionResult::Head(p) = run(s, "head 100") else {
    panic!()
  };
  p.rows
}
fn assert_same_rows(actual: &[Vec<CellValue>], expected: &[Vec<CellValue>]) {
  assert_eq!(actual.len(), expected.len());
  for (a, b) in actual.iter().zip(expected) {
    assert_eq!(a.len(), b.len());
    for (a, b) in a.iter().zip(b) {
      match (a, b) {
        (CellValue::Float(a), CellValue::Float(b)) => assert_eq!(a.to_bits(), b.to_bits()),
        _ => assert_eq!(a, b),
      }
    }
  }
}
fn close(a: f64, b: f64) {
  assert!((a - b).abs() < 1e-9, "{a} != {b}");
}

#[test]
fn fit_uses_exact_joint_sample_and_installs_owned_multinomial_state() {
  let f = Fixture::new();
  let mut s = f.load();
  let ExecutionResult::MultinomialLogit(r) = run(&mut s, "mlogit choice x, baseoutcome(1)") else {
    panic!()
  };
  assert_eq!(r.observation_count, 46);
  assert_eq!(r.category_counts, [7, 21, 18]);
  let sample = r.sample.as_ref().unwrap();
  assert_eq!(sample.total_observations, 50);
  assert_eq!(sample.dropped_observations, 4);
  assert_eq!(sample.retained_indices, (1..47).collect::<Vec<_>>());
  close(r.log_likelihood, -42.0751828674327);
  close(r.covariance[0][2], 0.191374078890336);
  for (i, want) in [2.0_f64.ln(), 2.0_f64.ln(), 3.0_f64.ln(), -2.0_f64.ln()]
    .iter()
    .enumerate()
  {
    close(r.coefficients[i].estimate.value, *want);
  }
  assert_eq!(
    s.state().estimation.unwrap().family(),
    EstimationFamily::MultinomialLogit
  );
}

#[test]
fn prediction_uses_current_predictors_only_while_effects_use_retained_design() {
  let f = Fixture::new();
  let mut s = f.load();
  run(&mut s, "mlogit choice x");
  let before = run(&mut s, "estat margins");
  let cache = s.state().estimation;
  run(&mut s, "predict p, pr outcome(1)");
  run(&mut s, "predict base, xb outcome(1)");
  let observed = rows(&mut s);
  assert_eq!(observed.len(), 50);
  assert!(matches!(observed[0][3],CellValue::Float(v) if (v-1.0/6.0).abs()<1e-10));
  for index in [47, 48] {
    assert_eq!(observed[index][3], CellValue::Null);
    assert_eq!(observed[index][4], CellValue::Null);
  }
  assert!(matches!(observed[49][3],CellValue::Float(v) if (v-1.0/6.0).abs()<1e-10));
  for (i, row) in observed.iter().enumerate() {
    if ![47, 48].contains(&i) {
      assert_eq!(row[4], CellValue::Float(0.0));
    }
  }
  run(&mut s, "replace x = 2");
  run(&mut s, "replace choice = 99");
  run(&mut s, "predict updated, pr outcome(2)");
  let want = 8.0 / (1.0 + 8.0 + 0.75);
  for row in rows(&mut s) {
    let CellValue::Float(p) = row[5] else {
      panic!()
    };
    close(p, want);
  }
  assert_eq!(run(&mut s, "estat margins"), before);
  assert_eq!(s.state().estimation, cache);
  for command in [
    "predict p, pr outcome(1)",
    "predict missing_level, pr outcome(99)",
    "predict bare, pr",
    "predict residual, residuals",
  ] {
    let state = s.state();
    let data = rows(&mut s);
    let _ = fail(&mut s, command);
    assert_eq!(s.state(), state);
    assert_same_rows(&rows(&mut s), &data);
  }
}

#[test]
fn overflowing_current_indices_fail_without_publishing_or_losing_retained_inference() {
  let f = Fixture::new();
  let mut s = f.load();
  run(&mut s, "replace x = x/10");
  run(&mut s, "mlogit choice x");
  let effects = run(&mut s, "estat margins");
  run(
    &mut s,
    r#"sql """SELECT id,choice,CAST('1.7976931348623157e308' AS DOUBLE) AS x FROM active""" into inflated"#,
  );
  let state = s.state();
  let data = rows(&mut s);
  let error = fail(&mut s, "predict bad, pr outcome(2)");
  assert!(
    error.to_string().contains("nonfinite linear index"),
    "{error}"
  );
  assert_eq!(s.state(), state);
  assert_same_rows(&rows(&mut s), &data);
  assert_eq!(run(&mut s, "estat margins"), effects);
}

#[test]
fn failed_new_fits_clear_stale_inference_but_do_not_mutate_data() {
  let f = Fixture::new();
  for command in [
    "mlogit missing x",
    "mlogit choice missing",
    "mlogit choice x x",
    "mlogit choice x, baseoutcome(99)",
  ] {
    let mut s = f.load();
    run(&mut s, "mlogit choice x");
    let before = rows(&mut s);
    let metadata = s.state().active_dataset;
    assert!(matches!(
      fail(&mut s, command),
      RuntimeError::MlogitFailed { .. }
    ));
    assert!(s.state().estimation.is_none());
    assert_eq!(s.state().active_dataset, metadata);
    assert_same_rows(&rows(&mut s), &before);
  }
}

#[test]
fn exact_decimal_categories_are_validated_before_rounding_and_after_exclusion() {
  let f = Fixture::new();
  for value in [
    "1.00000000000000000001",
    "9007199254740992.00000000000000000000",
  ] {
    let mut s = f.load();
    run(
      &mut s,
      &format!(
        r#"sql """SELECT id, CASE WHEN id=1 THEN CAST('{value}' AS DECIMAL(38,20)) ELSE CAST(choice AS DECIMAL(38,20)) END AS choice, x FROM active WHERE id<49""" into precise"#
      ),
    );
    let before = rows(&mut s);
    let error = fail(&mut s, "mlogit choice x");
    assert!(error.to_string().contains("exact integer"), "{error}");
    assert_same_rows(&rows(&mut s), &before);
  }
  let mut s = f.load();
  run(
    &mut s,
    r#"sql """SELECT id, CASE WHEN choice=2 THEN CAST('9007199254740991' AS DECIMAL(38,20)) ELSE CAST(choice AS DECIMAL(38,20)) END AS choice, x FROM active WHERE id<49""" into precise"#,
  );
  let ExecutionResult::MultinomialLogit(r) =
    run(&mut s, "mlogit choice x, baseoutcome(9007199254740991)")
  else {
    panic!()
  };
  assert_eq!(r.category_levels, [1, 3, 9_007_199_254_740_991]);
  assert_eq!(r.base_outcome, 9_007_199_254_740_991);
  close(r.log_likelihood, -42.0751828674327);
}

#[test]
fn at_means_reports_one_retained_design_point_with_joint_delta_inference() {
  let f = Fixture::new();
  let mut session = f.load();
  assert!(parse_command("estat margins, atmeans(x)").is_err());
  assert!(parse_command("estat margins, atmeans discrete(x)").is_err());
  assert!(matches!(
    fail(&mut session, "estat margins, atmeans"),
    RuntimeError::EstatMarginsFailed { .. }
  ));
  run(&mut session, "mlogit choice x");
  let saved = run(&mut session, "estat margins, atmeans");
  let ExecutionResult::MultinomialEffectsAtMeans(result) = &saved else {
    panic!("expected at-means effects");
  };
  assert_eq!(result.margins.observation_count, 46);
  assert_eq!(result.predictor_names, ["x"]);
  let mean = 9.0 / 23.0;
  close(result.predictor_means[0], mean);
  let weights = [1.0, 2.0_f64.powf(1.0 + mean), 3.0 * 2.0_f64.powf(-mean)];
  let total = weights.iter().sum::<f64>();
  let slopes = [0.0, 2.0_f64.ln(), -2.0_f64.ln()];
  let mean_slope = weights.iter().zip(slopes).map(|(w, b)| w * b).sum::<f64>() / total;
  for i in 0..weights.len() {
    close(result.probabilities[i], weights[i] / total);
    close(
      result.margins.effects[i].estimate.value,
      weights[i] / total * (slopes[i] - mean_slope),
    );
    assert!(result.margins.effects[i].estimate.standard_error > 0.0);
  }
  run(&mut session, "drop x choice");
  let state = session.state();
  assert_eq!(run(&mut session, "estat margins, atmeans"), saved);
  assert_eq!(session.state(), state);
}

#[test]
fn intercept_only_multinomial_at_means_reports_the_estimated_shares() {
  let f = Fixture::new();
  let mut session = f.load();
  run(&mut session, "drop if id > 46");
  run(&mut session, "mlogit choice");
  let ExecutionResult::MultinomialEffectsAtMeans(result) =
    run(&mut session, "estat margins, atmeans")
  else {
    panic!("expected at-means probability report");
  };
  assert!(result.predictor_means.is_empty() && result.margins.effects.is_empty());
  for (&actual, count) in result.probabilities.iter().zip([7, 21, 18]) {
    close(actual, f64::from(count) / 46.0);
  }
}

#[test]
fn iia_rebases_and_uses_the_retained_sample_after_active_columns_change() {
  let fixture = Fixture::new();
  let mut data = String::from("id,choice,x\n0,,0\n");
  let mut id = 1;
  let counts = [
    [18, 6, 8],
    [5, 6, 15],
    [10, 12, 13],
    [6, 6, 15],
    [4, 18, 10],
  ];
  for (x, counts) in (-2..=2).zip(counts) {
    for (category, count) in (1..=3).zip(counts) {
      for _ in 0..count {
        writeln!(data, "{id},{category},{x}").unwrap();
        id += 1;
      }
    }
  }
  fs::write(fixture.0.join("data.csv"), data).unwrap();
  let mut session = fixture.load();
  assert!(matches!(
    fail(&mut session, "estat iia, exclude(1)"),
    RuntimeError::EstatIiaFailed { .. }
  ));
  run(&mut session, "mlogit choice x, baseoutcome(1)");
  let full_state = session.state();
  let report = run(&mut session, "estat iia, exclude(1)");
  let ExecutionResult::MultinomialIia(test) = &report else {
    panic!("expected an IIA test");
  };
  assert_eq!(test.full_count, 152);
  assert_eq!(test.reduced_count, 109);
  assert_eq!(test.base_outcome, 2);
  assert_eq!(test.reduced_categories, [2, 3]);
  assert_eq!(test.parameter_names, ["3:intercept", "3:x"]);
  assert_eq!(test.degrees_of_freedom, 2);
  assert!(test.minimum_scaled_pivot > 0.0);
  assert_eq!(session.state(), full_state);

  run(&mut session, "drop x choice");
  let edited_state = session.state();
  assert_eq!(run(&mut session, "estat iia, exclude(1)"), report);
  assert_eq!(session.state(), edited_state);
}

#[test]
fn unavailable_iia_comparisons_preserve_data_and_the_full_fit() {
  let fixture = Fixture::new();
  let mut session = fixture.load();
  run(&mut session, "mlogit choice x");
  let before = session.state();
  let data = rows(&mut session);
  for (command, explanation) in [
    ("estat iia, exclude(1)", "not safely positive definite"),
    (
      "estat iia, exclude(10)",
      "absent from the retained categories",
    ),
  ] {
    assert!(matches!(
      fail(&mut session, command),
      RuntimeError::EstatIiaFailed { message } if message.contains(explanation)
    ));
    assert_eq!(session.state(), before);
    assert_same_rows(&rows(&mut session), &data);
  }
}

#[test]
fn multinomial_intervals_follow_current_rows_and_keep_the_fixed_base_index() {
  let fixture = Fixture::new();
  let mut s = fixture.load();
  run(&mut s, "mlogit choice x, baseoutcome(1)");
  let fit = s.state().estimation;
  run(
    &mut s,
    r#"sql """SELECT id,x FROM active ORDER BY id DESC""" into reversed"#,
  );
  for cmd in [
    "predict p, pr interval outcome(1) level(90)",
    "predict sp, pr se outcome(1)",
    "predict base, xb outcome(1) interval",
    "predict sbase, stdp outcome(1)",
    "predict eta, xb outcome(2) interval",
    "predict seta, xb se outcome(2)",
  ] {
    run(&mut s, cmd);
  }
  let data = rows(&mut s);
  assert_eq!(data.len(), 50);
  for (i, row) in data.iter().enumerate() {
    if matches!(i, 1 | 2) {
      assert!(row[2..].iter().all(|v| *v == CellValue::Null));
      continue;
    }
    let values = row[2..]
      .iter()
      .map(|c| {
        if let CellValue::Float(v) = c {
          *v
        } else {
          panic!()
        }
      })
      .collect::<Vec<_>>();
    let [p, lo, hi, sp, base, blo, bhi, sbase, eta, elo, ehi, seta] = values[..] else {
      panic!()
    };
    let CellValue::Float(x) = row[1] else {
      panic!()
    };
    let expected = 1. / (1. + 2. * 2f64.powf(x) + 3. * 2f64.powf(-x));
    close(p, expected);
    assert!(sp > 0. && seta > 0.);
    let logit = |z: f64| (z / (1. - z)).ln();
    close(
      logit(hi) - logit(p),
      1.6448536269514722 * sp / (p * (1. - p)),
    );
    close(logit(p) - logit(lo), logit(hi) - logit(p));
    for v in [base, blo, bhi, sbase] {
      assert_eq!(v, 0.);
    }
    close(eta, (1. + x) * 2f64.ln());
    close(ehi - eta, 1.959963984540054 * seta);
    close(eta - elo, ehi - eta);
  }
  assert_eq!(s.state().estimation, fit);
  run(&mut s, "generate conflict_UPPER = 1");
  let state = s.state();
  let snapshot = rows(&mut s);
  for cmd in [
    "predict conflict, pr outcome(3) interval",
    "predict eta, xb se outcome(1)",
    "predict bad, pr outcome(-2) interval",
    "predict bad, stdp outcome(4)",
  ] {
    fail(&mut s, cmd);
    assert_eq!(s.state(), state);
    assert_same_rows(&rows(&mut s), &snapshot);
  }
  run(&mut s, "replace x = 2");
  run(&mut s, "predict updated, pr outcome(2) interval");
  for row in rows(&mut s) {
    let CellValue::Float(p) = row[row.len() - 3] else {
      panic!()
    };
    close(p, 8. / 9.75);
  }
  assert_eq!(s.state().estimation, fit);
}
