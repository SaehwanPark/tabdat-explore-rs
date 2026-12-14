use tabdat_language::{Command, StregDistribution, parse_command};
#[test]
fn explicit_and_declared_rate_only_and_source_coefficient_forms() {
  for line in [
    "streg t, failure(d) dist(exponential)",
    "streg, dist(exponential)",
    "streg, DIST(EXPONENTIAL) ROBUST",
    "streg, dist(exponential) frailty(invgauss)",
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
    "streg x, dist(exponential) frailty(gamma)",
    "streg x, dist(exponential) nohr(y)",
    "streg x, dist(exponential) nohr nohr",
    "stcox x, nohr nohr",
    "stcox x, nohr(yes)",
  ] {
    assert!(parse_command(line).is_err(), "{line}");
  }
}

#[test]
fn hr_is_an_optional_serde_field_for_explicit_and_declared_ph_fits_only() {
  for line in [
    "streg x z, dist(weibull) frailty(invgauss)",
    "streg x, dist(exponential) frailty(invgauss) cluster(site)",
    "streg t x, failure(d) dist(exponential) frailty(invgauss) robust noconstant",
    "streg t x, failure(event) dist(gompertz) noconstant",
    "streg x, dist(exponential) cluster(g)",
    "stcox x z, robust",
    "stcox t x, failure(event) enter(start) cluster(g) kp",
  ] {
    let default = parse_command(line).unwrap();
    let hr = parse_command(&format!("{line} HR")).unwrap();
    assert_ne!(default, hr);
    assert!(
      !serde_json::to_string(&default)
        .unwrap()
        .contains("hazard_ratios")
    );
    let bytes = serde_json::to_string(&hr).unwrap();
    assert!(bytes.contains("\"hazard_ratios\":true"));
    assert_eq!(serde_json::from_str::<Command>(&bytes).unwrap(), hr);
    for bad in ["hr hr", "nohr hr", "hr NoHr", "hr(x)", "nohr(y)"] {
      assert!(parse_command(&format!("{line} {bad}")).is_err());
    }
  }
  for line in [
    "streg, hr dist(exponential)",
    "streg t, failure(d) dist(exponential) hr",
    "stcox, hr",
    "stcox t, hr failure(d)",
  ] {
    assert!(parse_command(line).is_err(), "{line}");
  }
}
