use std::path::PathBuf;
use tabdat_domain::ExecutionResult;
use tabdat_language::parse_command;
use tabdat_runtime::Session;

fn load() -> Session {
  let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
    .join("../tabdat-stats/tests/fixtures/normal_poisson/multivariate/input.csv");
  let mut s = Session::new();
  run(&mut s, &format!("use \"{}\"", path.display()));
  s
}

fn run(s: &mut Session, text: &str) -> ExecutionResult {
  s.execute(parse_command(text).unwrap()).unwrap()
}

fn lincom(s: &mut Session, text: &str) -> tabdat_domain::LincomResult {
  let ExecutionResult::Lincom(c) = run(s, text) else {
    panic!()
  };
  c
}

#[test]
fn panel_poisson_joint_inference_uses_full_covariance_and_survives_data_edits() {
  // Independent R fits on the 40-firm, 120-row, unbalanced fixture.
  // Conditional dummy GLM, shared gamma likelihood, adaptive normal quadrature.
  for (fit, mix, expected) in [
    (
      "fe",
      None,
      [
        -0.10539002961953,
        0.49488679903742,
        0.83135983793013,
        5.8820021068424,
        0.052812833799479,
      ],
    ),
    (
      "re",
      Some("lnalpha"),
      [
        0.45019993120257,
        0.38468529847814,
        0.24187741078079,
        19.790220574478,
        5.0420622638684e-05,
      ],
    ),
    (
      "re distribution(normal)",
      Some("lnsigma2"),
      [
        -0.07281194968462,
        0.3856528398413,
        0.8502481623461,
        1.0550946523866,
        0.59005039752689,
      ],
    ),
  ] {
    let mut s = load();
    run(&mut s, &format!("xtpoisson y x z, {fit} id(id)"));
    let (combination, hypothesis) = match mix {
      Some(name) => (
        format!("lincom _cons + 0.5 * x - 2 * z + 0.25 * {name} - 1"),
        format!("test (x + z = 0.25) (_cons - 0.1 * {name} = 0.5)"),
      ),
      None => (
        "lincom x + z - 0.3".into(),
        "test (x = 0.25) (z = -0.3)".into(),
      ),
    };
    let before = s.state();
    let c = lincom(&mut s, &combination);
    let test = run(&mut s, &hypothesis);
    let ExecutionResult::Test(t) = &test else {
      panic!()
    };
    assert!(t.is_chi2 && t.df == 2 && t.df_residual.is_none());
    assert!(c.df_residual.is_none() && c.ci_level == 95.);
    for (a, b) in [
      c.estimate,
      c.standard_error,
      c.p_value,
      t.statistic,
      t.p_value,
    ]
    .into_iter()
    .zip(expected)
    {
      assert!((a - b).abs() < 1e-9 * (1. + b.abs()), "{fit}: {a} vs {b}");
    }
    assert!((c.statistic - c.estimate / c.standard_error).abs() < 1e-12);
    assert!((c.ci_lower - (c.estimate - 1.9599639845401 * c.standard_error)).abs() < 1e-9);
    assert!((c.ci_upper - (c.estimate + 1.9599639845401 * c.standard_error)).abs() < 1e-9);
    assert_eq!(s.state(), before);
    run(&mut s, "keep if id <= 4");
    run(&mut s, "drop x z y");
    let subset = s.state();
    assert_eq!(lincom(&mut s, &combination), c);
    assert_eq!(run(&mut s, &hypothesis), test);
    assert_eq!(s.state(), subset);
  }
}

#[test]
fn panel_poisson_restriction_failures_preserve_fits_and_mixing_names_are_specific() {
  for (fit, invalid) in [
    ("fe", "_cons"),
    ("re", "lnsigma2"),
    ("re distribution(normal)", "lnalpha"),
  ] {
    let mut s = load();
    run(&mut s, &format!("xtpoisson y x z, {fit} id(id)"));
    let before = s.state();
    for text in [
      "lincom missing",
      "test x x",
      "lincom x, hr",
      "test (x = 0) (2 * x = 1)",
      &format!("lincom {invalid}"),
      &format!("test {invalid}"),
    ] {
      assert!(
        s.execute(parse_command(text).unwrap()).is_err(),
        "{fit} {text}"
      );
      assert_eq!(s.state(), before);
    }
    let c = lincom(&mut s, "lincom x - x + 2");
    assert_eq!(
      (c.estimate, c.standard_error, c.ci_lower, c.ci_upper),
      (2., 0., 2., 2.)
    );
    assert!(c.statistic.is_nan() && c.p_value.is_nan());
    let effect = lincom(&mut s, "lincom x");
    let ExecutionResult::Test(t) = run(&mut s, "test x") else {
      panic!()
    };
    assert!((effect.statistic.powi(2) - t.statistic).abs() < 1e-10);
    assert_eq!(s.state(), before);
    assert!(
      s.execute(parse_command("xtpoisson y x x, fe id(id)").unwrap())
        .is_err()
    );
    assert!(s.state().estimation.is_none());
    assert!(s.execute(parse_command("lincom x").unwrap()).is_err());
  }
}
