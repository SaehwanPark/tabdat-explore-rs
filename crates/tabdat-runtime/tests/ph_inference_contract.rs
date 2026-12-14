use tabdat_domain::ExecutionResult;
use tabdat_language::parse_command;
use tabdat_runtime::Session;

fn run(s: &mut Session, line: &str) -> ExecutionResult {
  s.execute(parse_command(line).unwrap_or_else(|e| panic!("{line}: {e}")))
    .unwrap_or_else(|e| panic!("{line}: {e}"))
}

fn sample() -> Session {
  let mut s = Session::new();
  let file = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/fixtures/duration_exponential/input.csv"
  );
  run(&mut s, &format!("use \"{file}\""));
  run(&mut s, "stset spell, failure(censor1)");
  s
}

fn rejected(s: &mut Session, lines: &[&str]) {
  let before = s.state();
  let signature = run(s, "datasignature");
  for &line in lines {
    assert!(
      s.execute(parse_command(line).unwrap_or_else(|e| panic!("{line}: {e}")))
        .is_err(),
      "{line}"
    );
    assert_eq!(s.state(), before, "{line}");
    assert_eq!(run(s, "datasignature"), signature);
  }
}
#[test]
fn ratios_use_saved_joint_variance_after_sources_change_and_omit_ancillary_coefficients() {
  for (model, extra) in [
    ("streg reprate age, dist(exponential) robust", ""),
    ("streg reprate age, dist(gompertz) noconstant", "gamma"),
    ("streg reprate age, dist(weibull) robust hr", "lnshape"),
    (
      "streg reprate age, dist(weibull) frailty(invgauss)",
      "lnfrailty",
    ),
    ("stcox reprate age, robust hr", ""),
    ("stcox reprate age, cluster(ui)", ""),
  ] {
    let mut s = sample();
    run(&mut s, model);
    let before = s.state();
    let line = "lincom reprate - 2 * age, hr";
    let ratio = run(&mut s, line);
    let ExecutionResult::HazardContrast(h) = &ratio else {
      panic!()
    };
    assert_eq!(h.conditional_on_frailty, extra == "lnfrailty");
    let ExecutionResult::Lincom(b) = run(&mut s, "lincom reprate - 2 * age") else {
      panic!()
    };
    assert_eq!(b.df_residual, None);
    assert_eq!(h.log_hazard_ratio.standard_error, b.standard_error);
    assert_eq!(h.hazard_ratio.value, Some(b.estimate.exp()));
    let ExecutionResult::Test(w) = run(&mut s, "test reprate = 2 * age") else {
      panic!()
    };
    assert!(w.is_chi2 && w.df == 1 && w.df_residual.is_none());
    assert!((w.statistic - b.statistic * b.statistic).abs() <= 1e-10 * (1. + w.statistic));
    if !extra.is_empty() {
      run(&mut s, &format!("lincom {extra}"));
      run(&mut s, &format!("test {extra}"));
      rejected(&mut s, &[&format!("lincom reprate + {extra}, hr")]);
    }
    assert_eq!(s.state(), before);
    run(&mut s, "replace age = 0");
    run(&mut s, "drop reprate");
    assert_eq!(ratio, run(&mut s, line));
    rejected(
      &mut s,
      &[
        "lincom age + 1, hr",
        "lincom age * reprate, hr",
        "lincom age - age, hr",
        "lincom _cons + age, hr",
        "lincom unknown",
        "test (age=0) (2 * age=0)",
      ],
    );
  }
}
#[test]
fn distinguish_intercepts_baselines_and_non_ph_fits_without_changing_their_contracts() {
  let mut s = sample();
  run(&mut s, "streg, dist(exponential)");
  let ExecutionResult::Lincom(b) = run(&mut s, "lincom _cons") else {
    panic!()
  };
  let ExecutionResult::Lincom(a) = run(&mut s, "lincom intercept") else {
    panic!()
  };
  assert_eq!(a.estimate, b.estimate);
  rejected(
    &mut s,
    &["lincom intercept, hr", "lincom _cons, hr", "test ui"],
  );
  run(&mut s, "stcox");
  rejected(
    &mut s,
    &["lincom ui", "lincom _cons", "test age", "lincom 1, hr"],
  );
  run(&mut s, "streg age, dist(weibull) noconstant");
  rejected(
    &mut s,
    &["lincom _cons", "lincom intercept", "lincom lnshape, hr"],
  );
  run(&mut s, "streg age ui, dist(exponential) cluster(ui)");
  rejected(&mut s, &["test age ui"]);
  run(&mut s, "regress spell age");
  rejected(&mut s, &["lincom age, hr"]);
  let ExecutionResult::Lincom(b) = run(&mut s, "lincom age") else {
    panic!()
  };
  assert_eq!(b.df_residual, Some(398));
}
