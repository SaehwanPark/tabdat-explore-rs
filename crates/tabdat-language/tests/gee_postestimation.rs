use tabdat_domain::{Command, GaussianGeeReportCovariance};
use tabdat_language::parse_command;

#[test]
fn explicit_postestimation_covariance_round_trips_for_all_families() {
  for specification in [
    "family(gaussian) link(identity) corr(exchangeable) sandwich(adjusted)",
    "family(gaussian) link(identity) corr(ar1) time(t)",
    "family(gaussian) link(identity) corr(unstructured) time(t) moments(pooledpivot)",
    "family(gaussian) link(log) corr(independent)",
    "family(poisson) link(log) corr(exchangeable)",
  ] {
    for (suffix, expected) in [
      ("", None),
      (
        "covariance(WORKING)",
        Some(GaussianGeeReportCovariance::Working),
      ),
      (
        "covariance(sandwich)",
        Some(GaussianGeeReportCovariance::Sandwich),
      ),
    ] {
      let parsed = parse_command(&format!("xtgee y x, id(g) {suffix} {specification}")).unwrap();
      let (Command::XtGee { command }
      | Command::XtGeeGaussianLog { command }
      | Command::XtGeePoisson { command }) = &parsed
      else {
        panic!("expected xtgee")
      };
      assert_eq!(command.covariance, expected);
      let wire = serde_json::to_value(&parsed).unwrap();
      assert_eq!(
        wire["payload"]["command"].get("covariance").is_some(),
        expected.is_some()
      );
      assert_eq!(serde_json::from_value::<Command>(wire).unwrap(), parsed);
    }
  }
}

#[test]
fn selection_is_singular_and_does_not_set_the_sandwich_adjustment() {
  for bad in [
    "covariance",
    "covariance()",
    "covariance(robust)",
    "covariance(adjusted)",
    "covariance(working sandwich)",
    "covariance(working) covariance(sandwich)",
    "covariance(working) covariance(working)",
    "sandwich(working)",
  ] {
    let line = format!("xtgee y x, family(gaussian) link(identity) corr(independent) id(g) {bad}");
    assert!(parse_command(&line).is_err(), "{line}");
  }
}
