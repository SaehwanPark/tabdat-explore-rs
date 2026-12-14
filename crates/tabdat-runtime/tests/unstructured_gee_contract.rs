use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use tabdat_domain::{CellValue, EstimationFamily, EstimationState, ExecutionResult};
use tabdat_language::parse_command;
use tabdat_runtime::Session;

static NEXT: AtomicUsize = AtomicUsize::new(0);

struct Fixture(PathBuf);

impl Fixture {
  fn new() -> Self {
    let path = std::env::temp_dir().join(format!(
      "tabdat-unstructured-gee-{}-{}",
      std::process::id(),
      NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir(&path).unwrap();
    let mut csv = String::from("id,year,y,x\n");
    for group in 0..80 {
      for period in 0..4 {
        let x = (group as f64 * 0.17).sin() + period as f64 * 0.13;
        let year = if period == 0 && group % 2 == 0 {
          "-0.0".to_owned()
        } else {
          (period as f64).to_string()
        };
        let seed = (group as u64 * 1_000_003 + period as u64 * 97_409 + 1) % 2_147_483_647;
        let uniform = (seed * 48_271 % 2_147_483_647) as f64 / 2_147_483_647.0;
        let noise = 0.5 * (uniform - 0.5);
        csv.push_str(&format!(
          "{group},{year},{:.17},{x:.17}\n",
          1.4 + 0.35 * x + noise
        ));
      }
    }
    std::fs::write(path.join("input.csv"), csv).unwrap();
    Self(path)
  }
}

impl Drop for Fixture {
  fn drop(&mut self) {
    let _ = std::fs::remove_dir_all(&self.0);
  }
}

fn run(session: &mut Session, text: &str) -> ExecutionResult {
  session
    .execute(parse_command(text).unwrap())
    .unwrap_or_else(|error| panic!("{text}: {error}"))
}

fn rejected(session: &mut Session, text: &str, expected: &str) {
  let before = session.state();
  let error = session
    .execute(parse_command(text).unwrap())
    .unwrap_err()
    .to_string();
  assert!(error.contains(expected), "{error}");
  assert_eq!(session.state(), before);
}

#[test]
fn unstructured_fit_is_retained_for_prediction_and_named_reports() {
  let fixture = Fixture::new();
  let mut session = Session::new();
  let path = fixture.0.join("input.csv");
  run(&mut session, &format!("use \"{}\"", path.display()));
  let ExecutionResult::GaussianGeeUnstructured(result) = run(
    &mut session,
    "xtgee y x, family(gaussian) link(identity) corr(unstructured) id(id) time(year)",
  ) else {
    panic!("expected an unstructured Gaussian GEE result");
  };
  assert_eq!(result.observation_count, 320);
  assert_eq!(result.group_count, 80);
  assert_eq!(result.period_count, 4);
  assert_eq!(result.time_variable, "year");
  assert_eq!(result.time_values, [0.0, 1.0, 2.0, 3.0]);
  assert_eq!(result.time_values[0].to_bits(), 0.0_f64.to_bits());
  assert_eq!(
    session.state().estimation.as_ref().unwrap().family(),
    EstimationFamily::GaussianGee
  );
  assert!(matches!(
    session.state().estimation,
    Some(EstimationState::GaussianGeeUnstructured(_))
  ));
  run(&mut session, "predict mean, xb");
  run(&mut session, "predict error, residuals");
  rejected(&mut session, "predict mean, xb", "already exists");
  run(&mut session, "estimates store pa, covariance(working)");
  run(
    &mut session,
    "estimates store pa_robust, covariance(sandwich)",
  );
  assert_eq!(
    session.state().stored_estimates["pa"].estimator,
    "gaussian_period_standardized_unstructured_gee"
  );
  assert!(matches!(
    run(&mut session, "estimates table pa pa_robust"),
    ExecutionResult::EstimateTable(_)
  ));
  let before = session.state();
  run(
    &mut session,
    "sql SELECT * FROM active WHERE NOT (id=0 AND year=0) into incomplete_panel",
  );
  let incomplete = session.state();
  let error = session
    .execute(
      parse_command(
        "xtgee y x, family(gaussian) link(identity) corr(unstructured) id(id) time(year)",
      )
      .unwrap(),
    )
    .unwrap_err()
    .to_string();
  assert!(
    error.contains("every entity") || error.contains("complete"),
    "{error}"
  );
  assert_eq!(session.state(), incomplete);
  assert_eq!(before.estimation, incomplete.estimation);
}

#[test]
fn exchangeable_fit_wire_stays_separate_and_unstructured_failures_keep_state() {
  let fixture = Fixture::new();
  let mut session = Session::new();
  let path = fixture.0.join("input.csv");
  run(&mut session, &format!("use \"{}\"", path.display()));
  assert!(matches!(
    run(
      &mut session,
      "xtgee y x, family(gaussian) link(identity) corr(exchangeable) id(id)"
    ),
    ExecutionResult::GaussianGee(_)
  ));
  let exchangeable = session.state().estimation.clone();
  rejected(
    &mut session,
    "xtgee y x, family(gaussian) link(identity) corr(unstructured) id(id) time(unknown_year)",
    "unknown time variable",
  );
  assert_eq!(session.state().estimation, exchangeable);
}

#[test]
fn ar1_orders_time_within_entity_and_retains_a_distinct_fit() {
  const FIT: &str = "xtgee y x, family(gaussian) link(identity) corr(ar1) id(id) time(year)";
  let fixture = Fixture::new();
  let mut session = Session::new();
  run(
    &mut session,
    &format!("use \"{}\"", fixture.0.join("input.csv").display()),
  );
  let ExecutionResult::GaussianGeeAr1(original) = run(&mut session, FIT) else {
    panic!("expected AR(1) fit");
  };
  run(
    &mut session,
    "sql SELECT * FROM active ORDER BY year DESC, id DESC into reordered",
  );
  let ExecutionResult::GaussianGeeAr1(permuted) = run(&mut session, FIT) else {
    panic!("expected AR(1) fit");
  };
  assert_eq!(
    (permuted.fit.observation_count, permuted.fit.group_count),
    (320, 80)
  );
  assert_eq!(permuted.fit.time_values, [0.0, 1.0, 2.0, 3.0]);
  assert_eq!(permuted.fit.time_values[0].to_bits(), 0.0_f64.to_bits());
  assert!((permuted.rho - original.rho).abs() < 1e-12);
  for (new_index, mean) in permuted.fit.fitted_means.iter().enumerate() {
    let period = 3 - new_index / 80;
    let group = 79 - new_index % 80;
    assert!((mean - original.fit.fitted_means[group * 4 + period]).abs() < 1e-12);
  }
  let state = session.state().estimation.unwrap();
  assert_eq!(state.family(), EstimationFamily::GaussianGee);
  let wire = serde_json::to_value(&state).unwrap();
  assert_eq!(
    serde_json::from_value::<EstimationState>(wire).unwrap(),
    state
  );
  rejected(&mut session, "estimates store ambiguous", "covariance");
  run(
    &mut session,
    "estimates store ar_working, covariance(working)",
  );
  run(&mut session, "estimates store ar_raw, covariance(sandwich)");
  let reports = session.state().stored_estimates;
  assert_eq!(reports["ar_working"].estimator, "gaussian_ar1_gee");
  assert_eq!(reports["ar_working"].covariance, "working_gaussian_ar1");
  assert_eq!(reports["ar_raw"].covariance, "unit_sandwich_uncorrected");
  assert_eq!(
    reports["ar_raw"]
      .panel
      .as_ref()
      .unwrap()
      .time_variable
      .as_deref(),
    Some("year")
  );

  for (query, expect) in [
    (
      "SELECT * REPLACE (2 * year AS year) FROM active",
      "consecutive",
    ),
    (
      "SELECT * REPLACE (NULL::DOUBLE AS year) FROM active",
      "exact integers",
    ),
    (
      "SELECT * REPLACE (CASE WHEN year = 1 THEN 1.0000000000000000001::DECIMAL(30,19) ELSE year::DECIMAL(30,19) END AS year) FROM active",
      "exact integers",
    ),
    (
      "SELECT * REPLACE (CAST(year AS BIGINT) + 9007199254740991 AS year) FROM active",
      "exact integers",
    ),
    (
      "SELECT * REPLACE (CASE WHEN id=0 AND year=0 THEN 1 ELSE year END AS year) FROM active",
      "exactly once",
    ),
    (
      "SELECT * FROM active WHERE NOT (id=0 AND year=0)",
      "exactly once",
    ),
    (
      "SELECT * REPLACE (CASE WHEN id=0 AND year=0 THEN NULL ELSE x END AS x) FROM active",
      "requires complete",
    ),
  ] {
    run(&mut session, "use reordered");
    run(&mut session, &format!("sql {query} into invalid_ar1"));
    rejected(&mut session, FIT, expect);
    assert_eq!(session.state().estimation.as_ref(), Some(&state));
  }
  run(&mut session, "use reordered");
  run(
    &mut session,
    "sql SELECT y, CASE WHEN id=0 THEN NULL ELSE x END AS x FROM active into new_rows",
  );
  run(&mut session, "predict mean");
  run(&mut session, "predict error, residuals");
  let ExecutionResult::Table(summary) = run(
    &mut session,
    "sql SELECT count(mean), count(error) FROM active WHERE x IS NULL",
  ) else {
    panic!("expected prediction summary");
  };
  assert_eq!(
    summary.rows,
    [vec![
      CellValue::SignedInteger(0),
      CellValue::SignedInteger(0)
    ]]
  );
  rejected(&mut session, "predict mean, xb", "already exists");
  assert_eq!(session.state().estimation, Some(state));
}

#[test]
fn ar1_bootstrap_is_read_only_with_requested_order_and_invalid_sample() {
  const FIT: &str = "xtgee y x, family(gaussian) link(identity) corr(ar1) id(id) time(year)";
  const BOOT: &str =
    "bootstrap y x, model(gaussian_ar1_gee) cluster(id) time(year) seed(10001) reps(4)";
  let fixture = Fixture::new();
  let mut session = Session::new();
  run(
    &mut session,
    &format!("use \"{}\"", fixture.0.join("input.csv").display()),
  );
  run(
    &mut session,
    "sql SELECT * FROM active ORDER BY year DESC, id DESC into reordered",
  );
  run(&mut session, FIT);
  run(&mut session, "estimates store point, covariance(working)");
  let before = session.state();
  let ExecutionResult::Ar1GeeBootstrap(result) = run(&mut session, BOOT) else {
    panic!("expected an AR(1) bootstrap report");
  };
  assert_eq!(result.cluster_labels[0], "79");
  assert_eq!(result.cluster_labels[79], "0");
  assert_eq!(result.replicate_coefficients.len(), 4);
  assert_eq!(result.replicate_cluster_indices[0].len(), 80);
  assert!(
    result
      .replicate_rhos
      .iter()
      .any(|rho| (rho - result.original_rho).abs() > 1e-4)
  );
  assert_eq!(session.state(), before);
  run(&mut session, "predict after_boot, xb");
  rejected(
    &mut session,
    "bootstrap y `i.id`, model(gaussian_ar1_gee) cluster(id) time(year) seed(10001) reps(4)",
    "without factors or interactions",
  );
  run(
    &mut session,
    "sql SELECT * FROM active WHERE NOT (id=0 AND year=0) into incomplete",
  );
  rejected(&mut session, BOOT, "exactly once");
}

#[test]
fn exchangeable_bootstrap_is_read_only_without_a_time_key() {
  const FIT: &str = "xtgee y x, family(gaussian) link(identity) corr(exchangeable) id(id)";
  const BOOT: &str =
    "bootstrap y x, model(gaussian_exchangeable_gee) cluster(id) seed(10001) reps(4)";
  let fixture = Fixture::new();
  let mut session = Session::new();
  run(
    &mut session,
    &format!("use \"{}\"", fixture.0.join("input.csv").display()),
  );
  let ExecutionResult::GaussianGee(original) = run(&mut session, FIT) else {
    panic!("expected an exchangeable Gaussian GEE fit");
  };
  assert_eq!(original.observation_count, 320);
  run(&mut session, "estimates store point, covariance(working)");
  let before = session.state();
  let ExecutionResult::ExchangeableGeeBootstrap(result) = run(&mut session, BOOT) else {
    panic!("expected an exchangeable Gaussian GEE bootstrap report");
  };
  assert_eq!(result.cluster_labels[0], "0");
  assert_eq!(result.cluster_labels[79], "79");
  assert_eq!(result.cluster_sizes, vec![4; 80]);
  assert_eq!(result.replicate_coefficients.len(), 4);
  assert_eq!(result.replicate_observation_counts.len(), 4);
  assert_eq!(result.replicate_cluster_indices[0].len(), 80);
  assert_eq!(session.state(), before);
  run(&mut session, "predict after_boot, xb");
  assert!(
    parse_command(
      "bootstrap y x, model(gaussian_exchangeable_gee) cluster(id) time(year) seed(10001) reps(4)"
    )
    .is_err()
  );
}

#[test]
fn pooled_pivot_snapshots_and_predictions_survive_refits_and_collapsed_weights() {
  let fixture = Fixture::new();
  let path = fixture.0.join("pivot.csv");
  let mut csv = String::from("id,year,y,x,bad\n");
  for g in (0..16).rev() {
    let s = |b: i32| if g & b == 0 { -1. } else { 1. };
    for t in [3, 1, 2, 0] {
      let x = s(1) + 0.25 * t as f64;
      let e = match t {
        0 => 2. * s(2),
        1 => 2. * s(2) + 0.25 * s(4),
        2 => 0.5 * s(4),
        _ => 0.75 * s(8),
      };
      csv.push_str(&format!(
        "p{g},{t},{},{},{}\n",
        1.4 + 0.35 * x + e,
        x,
        1.4 + 0.35 * x + s(2)
      ));
    }
  }
  std::fs::write(&path, csv).unwrap();
  let mut session = Session::new();
  run(&mut session, &format!("use \"{}\"", path.display()));
  let opts =
    "family(gaussian) link(identity) corr(unstructured) id(id) time(year) moments(pooledpivot)";
  let ExecutionResult::GaussianGeeUnstructured(result) =
    run(&mut session, &format!("xtgee y x, {opts}"))
  else {
    panic!()
  };
  let diag = result.pooled_pivot.as_ref().unwrap();
  assert_eq!(diag.zero_weight_time_values, [1.]);
  assert_eq!(diag.score_observation_count, 48);
  run(&mut session, "estimates store fitted, covariance(working)");
  run(&mut session, "estimates store raw, covariance(sandwich)");
  rejected(
    &mut session,
    &format!("xtgee bad x, {opts}"),
    "two positive pivots",
  );
  rejected(&mut session, "estimates store missing_choice", "covariance");
  run(&mut session, "predict xb0, xb");
  run(&mut session, "predict e0, residuals");
  let ExecutionResult::Table(table) = run(
    &mut session,
    "sql SELECT count(*) FROM active WHERE abs(xb0-(1.4+0.35*x))<1e-12 AND abs(xb0+e0-y)<1e-12",
  ) else {
    panic!()
  };
  assert_eq!(table.rows, [vec![CellValue::SignedInteger(64)]]);
  run(&mut session, "regress y x");
  let saved = &session.state().stored_estimates;
  for name in ["fitted", "raw"] {
    assert_eq!(
      saved[name].estimator,
      "gaussian_pooled_pivot_unstructured_gee"
    );
    assert_eq!(
      saved[name].panel.as_ref().unwrap().pooled_pivot.as_ref(),
      Some(diag)
    );
  }
  assert_eq!(saved["fitted"].covariance, "working_gaussian_pooled_pivot");
  assert_eq!(saved["raw"].covariance, "unit_sandwich_uncorrected");
}

#[test]
fn group_adjustment_does_not_change_working_fits_and_follows_saved_covariance() {
  let fixture = Fixture::new();
  let mut s = Session::new();
  run(
    &mut s,
    &format!("use \"{}\"", fixture.0.join("input.csv").display()),
  );
  let specs = [
    "corr(independent)",
    "corr(exchangeable)",
    "corr(ar1) time(year)",
    "corr(unstructured) time(year)",
    "corr(unstructured) time(year) moments(pooledpivot)",
  ];
  for (i, spec) in specs.iter().enumerate() {
    let command = format!("xtgee y x, family(gaussian) link(identity) id(id) {spec}");
    let fit = |s: &mut Session, suffix: &str| {
      let (working, sandwich, means) = match run(s, &format!("{command}{suffix}")) {
        ExecutionResult::GaussianGee(r) => (r.working, r.sandwich, r.fitted_means),
        ExecutionResult::GaussianGeeAr1(r) => (r.fit.working, r.fit.sandwich, r.fit.fitted_means),
        ExecutionResult::GaussianGeeUnstructured(r) => (r.working, r.sandwich, r.fitted_means),
        _ => panic!(),
      };
      (working, sandwich, means)
    };
    let (working, raw, means) = fit(&mut s, "");
    assert!(raw.group_adjustment.is_none());
    run(
      &mut s,
      &format!("estimates store raw{i}, covariance(sandwich)"),
    );
    let (same, adj, predicted) = fit(&mut s, " sandwich(adjusted)");
    assert_eq!(working, same);
    assert_eq!(means, predicted);
    assert_eq!(adj, raw.with_group_adjustment(80).unwrap());
    let before = s.state().estimation;
    run(
      &mut s,
      &format!("estimates store adj{i}, covariance(sandwich)"),
    );
    run(
      &mut s,
      &format!("estimates store work{i}, covariance(working)"),
    );
    assert_eq!(before, s.state().estimation);
    rejected(
      &mut s,
      &format!("estimates store adj{i}, covariance(working)"),
      "already",
    );
    let saved = s.state().stored_estimates;
    let a = &saved[&format!("adj{i}")];
    let r = &saved[&format!("raw{i}")];
    let w = &saved[&format!("work{i}")];
    assert_eq!(a.covariance, "unit_sandwich_G_over_G_minus_1");
    assert_eq!(
      a.panel.as_ref().unwrap().sandwich_adjustment,
      Some(80. / 79.)
    );
    assert_eq!(r.covariance, "unit_sandwich_uncorrected");
    assert!(r.panel.as_ref().unwrap().sandwich_adjustment.is_none());
    assert!(w.panel.as_ref().unwrap().sandwich_adjustment.is_none());
    assert_eq!(a.covariance_matrix, adj.covariance);
    assert_eq!(r.covariance_matrix, raw.covariance);
    assert_eq!(w.covariance_matrix, working.covariance);
    assert_eq!(a.cluster_count, Some(80));
    assert!(a.df_residual.is_none() && a.inference_degrees_of_freedom.is_none());
    assert_eq!(a.sample, w.sample);
    assert_eq!(a.sample, r.sample);
  }
  rejected(
    &mut s,
    "xtgee y x, family(gaussian) link(identity) corr(ar1) id(id) time(bad) sandwich(adjusted)",
    "unknown time",
  );
  for spec in [
    "family(poisson) link(log) corr(exchangeable)",
    "family(gaussian) link(log) corr(independent)",
  ] {
    let mut cmd = parse_command(&format!("xtgee y x, id(id) {spec}")).unwrap();
    match &mut cmd {
      tabdat_domain::Command::XtGeePoisson { command }
      | tabdat_domain::Command::XtGeeGaussianLog { command } => command.adjusted_sandwich = true,
      _ => panic!(),
    }
    let before = s.state();
    assert!(s.execute(cmd).is_err());
    assert_eq!(before, s.state());
  }
}

#[test]
fn gaussian_draw_tables_match_paired_refits_and_leave_the_source_model_intact() {
  use CellValue::{Float, SignedInteger, Text};
  use tabdat_domain::BootstrapDrawsReport;
  let fixture = Fixture::new();
  for (method, rows) in [
    ("model(gaussian_ar1_gee) time(year)", "true"),
    ("model(gaussian_exchangeable_gee)", "year > 0 OR id % 2 = 0"),
  ] {
    let mut session = Session::new();
    run(
      &mut session,
      &format!("use \"{}\"", fixture.0.join("input.csv").display()),
    );
    run(
      &mut session,
      &format!("sql SELECT * FROM active WHERE {rows} ORDER BY year DESC, id DESC into source"),
    );
    run(&mut session, "regress y x");
    run(&mut session, "estimates store original");
    let base = format!("bootstrap y x, {method} cluster(id) seed(10001) reps(8)");
    let original = run(&mut session, &base);
    let mut before = session.state();
    rejected(
      &mut session,
      &format!("{base} coefdraws(source)"),
      "already exists",
    );
    let command = format!("{base} coefdraws(pairs)");
    let ExecutionResult::BootstrapDraws(output) = run(&mut session, &command) else {
      panic!()
    };
    assert_eq!(output.dataset.row_count, 16);
    before.named_tables.insert("pairs".into(), output.dataset);
    assert_eq!(session.state(), before);
    let (coefficients, counts) = match (original, output.report) {
      (ExecutionResult::Ar1GeeBootstrap(expected), BootstrapDrawsReport::Ar1Gee(r)) => {
        assert_eq!(*expected, r);
        (r.replicate_coefficients, vec![320; 8])
      }
      (
        ExecutionResult::ExchangeableGeeBootstrap(expected),
        BootstrapDrawsReport::ExchangeableGee(r),
      ) => {
        assert_eq!(*expected, r);
        assert!(r.replicate_observation_counts.iter().any(|&n| n != 280));
        for (draw, &n) in r
          .replicate_cluster_indices
          .iter()
          .zip(&r.replicate_observation_counts)
        {
          assert_eq!(draw.iter().map(|&i| r.cluster_sizes[i]).sum::<usize>(), n);
        }
        (r.replicate_coefficients, r.replicate_observation_counts)
      }
      _ => panic!(),
    };
    rejected(&mut session, &command, "already exists");
    run(&mut session, "predict retained");
    run(&mut session, "use pairs");
    let ExecutionResult::Table(table) = run(&mut session, "sql SELECT * FROM active") else {
      panic!()
    };
    assert_eq!(table.rows.len(), 16);
    for (i, row) in table.rows.iter().enumerate() {
      let (r, j) = (i / 2, i % 2);
      assert_eq!(
        row,
        &[
          SignedInteger((r + 1) as i128),
          SignedInteger(counts[r] as i128),
          SignedInteger(j as i128),
          Text(["_cons", "x"][j].into()),
          Float(coefficients[r][j])
        ]
      );
    }
    run(&mut session, "use source");
    run(
      &mut session,
      "sql SELECT * REPLACE(NULL::DOUBLE AS x) FROM active into bad",
    );
    rejected(
      &mut session,
      &format!("{base} coefdraws(never)"),
      "at least one complete observation",
    );
    let mut forged = parse_command(&command).unwrap();
    match &mut forged {
      tabdat_domain::Command::Ar1GeeBootstrap { command } => {
        command.draw_table = Some("active".into())
      }
      tabdat_domain::Command::ExchangeableGeeBootstrap { command } => {
        command.draw_table = Some("active".into())
      }
      _ => panic!(),
    }
    let state = session.state();
    assert!(
      session
        .execute(forged)
        .unwrap_err()
        .to_string()
        .contains("active")
    );
    assert_eq!(session.state(), state);
  }
}

#[test]
fn selected_working_raw_and_adjusted_blocks_drive_all_identity_inference() {
  let fixture = Fixture::new();
  for spec in [
    "corr(independent)",
    "corr(exchangeable)",
    "corr(ar1) time(year)",
    "corr(unstructured) time(year)",
    "corr(unstructured) time(year) moments(pooledpivot)",
  ] {
    let mut s = Session::new();
    run(
      &mut s,
      &format!("use \"{}\"", fixture.0.join("input.csv").display()),
    );
    let base = format!("xtgee y x, family(gaussian) link(identity) id(id) {spec}");
    for (key, options, working) in [
      ("w", "covariance(working) sandwich(adjusted)", true),
      ("r", "covariance(sandwich)", false),
      ("a", "covariance(sandwich) sandwich(adjusted)", false),
    ] {
      let (w, v) = match run(&mut s, &format!("{base} {options}")) {
        ExecutionResult::GaussianGee(fit) => (fit.working, fit.sandwich),
        ExecutionResult::GaussianGeeUnstructured(fit) => (fit.working, fit.sandwich),
        ExecutionResult::GaussianGeeAr1(fit) => (fit.fit.working, fit.fit.sandwich),
        _ => panic!(),
      };
      let original = s.state().estimation;
      let block = if working { w } else { v };
      let ExecutionResult::Lincom(c) = run(&mut s, "lincom x") else {
        panic!()
      };
      assert_eq!(c.df_residual, None);
      assert!((c.standard_error - block.coefficients[1].standard_error).abs() < 1e-13);
      let ExecutionResult::Test(t) = run(&mut s, "test x") else {
        panic!()
      };
      assert!(t.is_chi2 && t.df_residual.is_none());
      assert!((t.statistic - block.wald_statistic).abs() < 1e-10);
      for (suffix, options) in [
        ("mu", "mu interval level(90)"),
        ("xb", "xb interval level(90)"),
        ("se", "stdp"),
        ("ms", "mu se"),
      ] {
        run(&mut s, &format!("predict {key}{suffix}, {options}"));
      }
      run(
        &mut s,
        &format!(
          "sql SELECT CASE WHEN COUNT({key}mu)=320 AND max(abs({key}mu-{key}xb)+abs({key}mu_lower-{key}xb_lower)+abs({key}mu_upper-{key}xb_upper)+abs({key}ms-{key}se))<1e-13 THEN 1 ELSE error('identity link mismatch') END AS ok FROM active"
        ),
      );
      assert_eq!(s.state().estimation, original);
    }
    run(
      &mut s,
      "sql SELECT CASE WHEN max(abs(amu-rmu)+abs(wmu-rmu)+abs(ase/rse-sqrt(80.0/79.0)))<1e-12 AND max(abs(wse-rse))>1e-6 THEN 1 ELSE error('GEE covariance transfer') END AS ok FROM active",
    );
  }
}

#[test]
fn resampling_diagnostic_preserves_live_reports_and_rejects_bad_grids() {
  let f = Fixture::new();
  let mut s = Session::new();
  let path = f.0.join("input.csv");
  run(&mut s, &format!("use \"{}\"", path.display()));
  run(&mut s, "regress y x");
  run(&mut s, "estimates store previous");
  run(&mut s, "label variable y \"Outcome\"");
  let before = s.state();
  let cmd = "bootstrap y x, model(gaussian_pooled_pivot_gee) diagnose cluster(id) time(year) seed(10001) reps(5)";
  let ExecutionResult::PooledPivotStability(report) = run(&mut s, cmd) else {
    panic!()
  };
  assert_eq!(s.state(), before);
  assert_eq!(report.successful, 5);
  assert_eq!(report.failed, 0);
  assert_eq!(report.parameter_names, ["_cons", "x"]);
  assert_eq!(report.time_values, [0.0, 1.0, 2.0, 3.0]);
  assert_eq!(report.sample.retained_indices, (0..320).collect::<Vec<_>>());
  assert_eq!(report.cluster_labels.len(), 80);
  rejected(
    &mut s,
    &cmd.replace("y x,", "y x x,"),
    "duplicate design term",
  );
  rejected(&mut s, &cmd.replace("time(year)", "time(id)"), "xtgee");
  run(&mut s, "predict fitted, xb");
  run(
    &mut s,
    "sql SELECT * FROM active WHERE NOT (id=0 AND year=1) into incomplete",
  );
  rejected(&mut s, cmd, "every entity");
}
