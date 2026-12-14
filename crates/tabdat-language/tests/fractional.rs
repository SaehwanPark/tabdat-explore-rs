use tabdat_language::{Command, FracRegCommand, FractionalLink, parse_command};

#[test]
fn fractional_links_retain_ordered_source_terms_covariance_and_intercept() {
  for (line, link, group, constant) in [
    (
      "fracreg logit y x i.g##c.z",
      FractionalLink::Logit,
      None,
      true,
    ),
    (
      "fracreg logit y x i.g##c.z, robust",
      FractionalLink::Logit,
      None,
      true,
    ),
    (
      "FRACREG PROBIT y x i.g##c.z, noconstant cluster(person)",
      FractionalLink::Probit,
      Some("person"),
      false,
    ),
  ] {
    assert_eq!(
      parse_command(line).unwrap(),
      Command::FracReg {
        command: FracRegCommand {
          link,
          outcome: "y".into(),
          predictors: vec!["x".into(), "i.g##c.z".into()],
          cluster_variable: group.map(str::to_string),
          include_intercept: constant,
        }
      }
    );
  }
}

#[test]
fn malformed_fractional_links_designs_and_inference_options_are_rejected() {
  for line in [
    "fracreg",
    "fracreg y x",
    "fracreg logit share",
    "fracreg cloglog share x",
    "fracreg `logit` share x",
    "fracreg logit i.y x",
    "fracreg logit share x,",
    "fracreg logit y x if ok",
    "fracreg probit y x, robust cluster(g)",
    "fracreg probit y x, robust robust",
    "fracreg logit y x, noconstant noconstant",
    "fracreg logit y x, cluster(g h)",
    "fracreg logit y x, cluster(g) cluster(g)",
    "fracreg logit y x, noconstant(x)",
    "fracreg probit share x, weight(n)",
    "fracreg probit share x, offset(z)",
    "fracreg logit y x, exposure(z)",
    "fracreg probit share x, vce(ols)",
  ] {
    assert!(parse_command(line).is_err(), "{line}");
  }
}
