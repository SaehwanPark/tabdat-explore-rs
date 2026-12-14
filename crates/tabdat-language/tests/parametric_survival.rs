use tabdat_language::{Command, StregDistribution, parse_command};
#[test]
fn explicit_and_declared_rate_only_and_source_coefficient_forms() {
  for line in [
    "streg t, failure(d) dist(exponential)",
    "streg, dist(exponential)",
    "streg, DIST(EXPONENTIAL) ROBUST",
  ] {
    match parse_command(line).unwrap() {
      Command::Streg { command } => {
        assert!(command.predictors.is_empty() && command.include_intercept);
        assert_eq!(command.distribution, StregDistribution::Exponential);
      }
      Command::DeclaredStreg { command } => {
        assert!(command.predictors.is_empty() && command.include_intercept);
        assert_eq!(command.distribution, StregDistribution::Exponential);
      }
      _ => panic!(),
    }
  }
  for line in [
    "streg x, nohr robust dist(exponential)",
    "streg x, nohr robust dist(weibull)",
    "streg x, nohr robust dist(gompertz)",
    "stcox x, nohr robust",
    "stcox t x, nohr failure(d) cluster(id)",
    "streg t x, nohr failure(d) dist(exponential) cluster(site) noconstant",
  ] {
    let cmd = parse_command(line).unwrap();
    assert_eq!(cmd, parse_command(&line.replace("nohr ", "")).unwrap());
    assert_eq!(
      cmd,
      serde_json::from_value::<Command>(serde_json::to_value(&cmd).unwrap()).unwrap()
    );
  }
}
#[test]
fn reject_missing_predictors_for_other_families_or_empty_indices_and_malformed_switches() {
  for line in [
    "streg t, failure(d) dist(gompertz)",
    "streg, dist(weibull)",
    "streg, dist(exponential) noconstant",
    "streg t, failure(d) noconstant dist(exponential)",
    "streg x, dist(exponential) robust cluster(id)",
    "streg x, dist(exponential) frailty(invgauss)",
    "streg x, dist(exponential) nohr(y)",
    "streg x, dist(exponential) nohr nohr",
    "stcox x, nohr nohr",
    "stcox x, nohr(yes)",
  ] {
    assert!(parse_command(line).is_err(), "{line}");
  }
}
