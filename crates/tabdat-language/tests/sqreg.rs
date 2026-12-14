use tabdat_language::{Command, CommandEffect, parse_command};

#[test]
fn joint_quantiles_are_typed_and_separate_from_bootstrap_reports() {
  let parsed = parse_command(
    "sqreg y x z, quantiles(.05 .125 .5) seed(18446744073709551615) cluster(g) noconstant",
  )
  .unwrap();
  assert_eq!(parsed.name(), "sqreg");
  assert_eq!(parsed.effects(), &[CommandEffect::Read]);
  let Command::Sqreg { command } = &parsed else {
    panic!("sqreg")
  };
  assert_eq!(command.quantiles, [".05", ".125", ".5"]);
  assert_eq!(command.bootstrap.seed, u64::MAX);
  assert_eq!(command.bootstrap.replications, 200);
  assert_eq!(
    command.bootstrap.regression.cluster_variable.as_deref(),
    Some("g")
  );
  assert!(!command.bootstrap.regression.include_intercept);
  assert!(parse_command("predict nope, equation(q50) pr").is_err());
  assert!(parse_command("sqreg y x i.group, quantiles(.25 .75) seed(7)").is_err());
  assert!(parse_command("sqreg y x \"i.group\", quantiles(.25 .75) seed(7)").is_err());
  let bytes = serde_json::to_vec(&parsed).unwrap();
  assert_eq!(serde_json::from_slice::<Command>(&bytes).unwrap(), parsed);
  for line in [
    "lincom q75__x - q25__x",
    "test (q25__x = q50__x) (q50__x = q75__x)",
    "predict m, equation(q12_5) xb interval level(90)",
    "predict r, residuals equation(q05)",
    "predict u, equation(q50) stdp",
  ] {
    parse_command(line).unwrap();
  }
}

#[test]
fn joint_regression_requires_explicit_common_draws_and_a_valid_grid() {
  for opts in [
    "seed(1)",
    "quantiles(.25 .75)",
    "quantiles(.5) seed(1)",
    "quantiles(.2 .2) seed(7)",
    "quantiles(.1 .96) seed(1)",
    "quantiles(.25 .75) seed(7) reps(1)",
    "quantiles(.25 .75) seed(7) contrast(x)",
    "quantiles(.25 .75) seed(7) coefdraws(tab)",
    "quantiles(.25 .75) seed(7) robust",
    "quantiles(.25 .75) seed(7) cluster(g) cluster(z)",
    "seed(7) model(poisson) cluster(g)",
  ] {
    assert!(
      parse_command(&format!("sqreg y x, {opts}")).is_err(),
      "{opts}"
    );
  }
}
