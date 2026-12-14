use tabdat_domain::Command;
use tabdat_language::parse_command;

#[test]
fn gaussian_identity_exchangeable_requires_explicit_group() {
  let Command::XtGee { command } =
    parse_command("xtgee y x z, family(gaussian) link(identity) corr(exchangeable) id(commune)")
      .unwrap()
  else {
    panic!()
  };
  assert_eq!(command.outcome, "y");
  assert_eq!(command.predictors, ["x", "z"]);
  assert_eq!(command.entity_variable, "commune");
  assert!(!command.independent);
  assert_eq!(command.time_variable, None);
  assert!(
    parse_command("xtgee y x, id(i) corr(EXCHANGEABLE) link(IDENTITY) family(GAUSSIAN)").is_ok()
  );
}

#[test]
fn gaussian_identity_independent_has_no_time_key() {
  let Command::XtGee { command } =
    parse_command("xtgee y x, family(gaussian) link(identity) corr(independent) id(person)")
      .unwrap()
  else {
    panic!()
  };
  assert!(command.independent);
  assert_eq!(command.time_variable, None);
  assert!(
    parse_command(
      "xtgee y x, family(gaussian) link(identity) corr(independent) id(person) time(year)"
    )
    .is_err()
  );
  assert!(
    parse_command("xtgee y x, family(poisson) link(log) corr(independent) id(person)").is_err()
  );
}

#[test]
fn gaussian_identity_unstructured_requires_one_time_variable() {
  let Command::XtGee { command } = parse_command(
    "xtgee y x, family(gaussian) link(identity) corr(unstructured) id(person) time(year)",
  )
  .unwrap() else {
    panic!()
  };
  assert_eq!(command.entity_variable, "person");
  assert_eq!(command.time_variable.as_deref(), Some("year"));
  assert!(
    parse_command(
      "xtgee y x, family(gaussian) link(identity) corr(UNSTRUCTURED) id(person) time(year)"
    )
    .is_ok()
  );
}

#[test]
fn gaussian_identity_ar1_requires_one_time_variable() {
  let Command::XtGee { command } =
    parse_command("xtgee y x, id(person) time(year) corr(AR1) link(identity) family(gaussian)")
      .unwrap()
  else {
    panic!("expected Gaussian GEE");
  };
  assert!(command.ar1);
  assert!(!command.independent);
  assert_eq!(command.time_variable.as_deref(), Some("year"));
}

#[test]
fn ar1_group_bootstrap_requires_explicit_keys_and_seed() {
  let Command::Ar1GeeBootstrap { command } = parse_command(
    "bootstrap y x, time(period) model(GAUSSIAN_AR1_GEE) cluster(person) seed(18446744073709551615) reps(500)",
  )
  .unwrap() else {
    panic!("expected Gaussian AR(1) bootstrap");
  };
  assert_eq!(command.entity_variable, "person");
  assert_eq!(command.time_variable, "period");
  assert_eq!(command.seed, u64::MAX);
  assert_eq!(command.replications, 500);
  assert_eq!(command.predictors, ["x"]);
  for input in [
    "bootstrap y x, model(gaussian_ar1_gee) cluster(id) seed(1)",
    "bootstrap y x, model(gaussian_ar1_gee) cluster(id) time(t u) seed(1)",
    "bootstrap y x, model(gaussian_ar1_gee) time(t) seed(1)",
    "bootstrap y x, model(gaussian_ar1_gee) cluster(id) time(t)",
    "bootstrap y x, model(gaussian_ar1_gee) cluster(id) time(t) seed(1) reps(501)",
    "bootstrap y x, model(gaussian_ar1_gee) cluster(id) time(t) seed(1) noconstant",
    "bootstrap y x, model(gaussian_ar1_gee) cluster(id) time(t) seed(1) quantiles(.5)",
    "bootstrap y x, model(gaussian_ar1_gee) cluster(id) time(t) seed(1) contrast(x)",
    "bootstrap y x, model(normal_poisson_re) cluster(id) time(t) seed(1)",
    "bootstrap y x, cluster(id) time(t) seed(1)",
  ] {
    assert!(parse_command(input).is_err(), "{input}");
  }
}

#[test]
fn exchangeable_group_bootstrap_requires_explicit_cluster_and_seed() {
  let Command::ExchangeableGeeBootstrap { command } = parse_command(
    "bootstrap y x z, model(GAUSSIAN_EXCHANGEABLE_GEE) cluster(person) seed(18446744073709551615) reps(500)",
  )
  .unwrap() else {
    panic!("expected Gaussian exchangeable GEE bootstrap");
  };
  assert_eq!(command.entity_variable, "person");
  assert_eq!(command.seed, u64::MAX);
  assert_eq!(command.replications, 500);
  assert_eq!(command.predictors, ["x", "z"]);
  for input in [
    "bootstrap y x, model(gaussian_exchangeable_gee) seed(1)",
    "bootstrap y x, model(gaussian_exchangeable_gee) cluster(id) seed(1) time(t)",
    "bootstrap y x, model(gaussian_exchangeable_gee) cluster(id)",
    "bootstrap y x, model(gaussian_exchangeable_gee) cluster(id) seed(1) reps(501)",
    "bootstrap y x, model(gaussian_exchangeable_gee) cluster(id) seed(1) noconstant",
    "bootstrap y x, model(gaussian_exchangeable_gee) cluster(id) seed(1) quantiles(.5)",
    "bootstrap y x, model(gaussian_exchangeable_gee) cluster(id) seed(1) contrast(x)",
    "bootstrap y x, model(gaussian_exchangeable_gee) cluster(id j) seed(1)",
  ] {
    assert!(parse_command(input).is_err(), "{input}");
  }
}

#[test]
fn incomplete_or_unsupported_gee_forms_are_rejected() {
  for text in [
    "xtgee y x",
    "xtgee y, family(gaussian) link(identity) corr(exchangeable) id(i)",
    "xtgee y x, link(identity) corr(exchangeable) id(i)",
    "xtgee y x, family(poisson) link(identity) corr(exchangeable) id(i)",
    "xtgee y x, family(gaussian) link(log) corr(exchangeable) id(i)",
    "xtgee y x, family(gaussian) link(identity) corr(independence) id(i)",
    "xtgee y x, family(gaussian) link(identity) corr(exchangeable)",
    "xtgee y x, family(gaussian) link(identity) corr(exchangeable) id(i j)",
    "xtgee y x, family(gaussian) family(gaussian) link(identity) corr(exchangeable) id(i)",
    "xtgee y x, family(gaussian) link(identity) corr(exchangeable) id(i) robust",
    "xtgee y x, family(gaussian) link(identity) corr(exchangeable) id(i) time(t)",
    "xtgee y x, family(gaussian) link(identity) corr(unstructured) id(i)",
    "xtgee y x, family(gaussian) link(identity) corr(exchangeable) id(i) time(t)",
    "xtgee y x, family(gaussian) link(identity) corr(unstructured) id(i) time(t u)",
    "xtgee y x, family(gaussian) link(identity) corr(unstructured) id(i) time(t) time(u)",
    "xtgee y x, family(poisson) link(log) corr(unstructured) id(i) time(t)",
    "xtgee y x, family(gaussian) link(identity) corr(ar1) id(i)",
    "xtgee y x, family(gaussian) link(identity) corr(ar1) id(i) time(t u)",
    "xtgee y x, family(poisson) link(log) corr(ar1) id(i) time(t)",
    "xtgee y x if z>0, family(gaussian) link(identity) corr(exchangeable) id(i)",
  ] {
    assert!(parse_command(text).is_err(), "accepted {text}");
  }
}

#[test]
fn gaussian_log_gee_has_a_distinct_untimed_independent_wire() {
  let text = "xtgee y x z, id(g) family(Gaussian) link(LOG) corr(independent)";
  let cmd = parse_command(text).unwrap();
  let Command::XtGeeGaussianLog { command } = &cmd else {
    panic!()
  };
  assert_eq!(cmd.name(), "xtgee");
  assert_eq!(command.predictors, ["x", "z"]);
  assert!(command.independent && !command.ar1 && command.time_variable.is_none());
  let wire = serde_json::to_value(&cmd).unwrap();
  assert_eq!(wire["kind"], "xt_gee_gaussian_log");
  assert_eq!(serde_json::from_value::<Command>(wire).unwrap(), cmd);
  let identity = parse_command(&text.replace("LOG", "identity")).unwrap();
  assert_eq!(serde_json::to_value(identity).unwrap()["kind"], "xt_gee");
  for bad in ["exchangeable", "ar1", "unstructured"] {
    assert!(parse_command(&text.replace("independent", bad)).is_err());
  }
  for bad in ["time(year)", "robust", "id(g)", "offset(o)"] {
    assert!(parse_command(&format!("{text} {bad}")).is_err());
  }
}

#[test]
fn pooled_pivot_requires_explicit_unstructured_gaussian_time_design() {
  let base = "xtgee y x, id(i) family(gaussian) link(identity)";
  let fit = format!("{base} corr(unstructured) time(t)");
  for (suffix, pooled) in [("", false), (" moments(PooledPivot)", true)] {
    let Command::XtGee { command } = parse_command(&format!("{fit}{suffix}")).unwrap() else {
      panic!()
    };
    assert_eq!(command.pooled_pivot, pooled);
    assert!(!command.ar1 && !command.independent);
    assert_eq!(command.time_variable.as_deref(), Some("t"));
  }
  for request in [
    format!("{fit} moments"),
    format!("{fit} moments()"),
    format!("{fit} moments(pooledpivot extra)"),
    format!("{fit} moments(pooled)"),
    format!("{fit} moments(pooledpivot) moments(pooledpivot)"),
    format!("{base} corr(ar1) time(t) moments(pooledpivot)"),
    format!("{base} corr(independent) moments(pooledpivot)"),
    format!("{base} corr(exchangeable) moments(pooledpivot)"),
    format!("{base} corr(unstructured) moments(pooledpivot)"),
    "xtgee y x, id(i) family(poisson) link(log) corr(exchangeable) moments(pooledpivot)".into(),
    "xtgee y x, id(i) family(gaussian) link(log) corr(independent) moments(pooledpivot)".into(),
  ] {
    assert!(parse_command(&request).is_err(), "{request}");
  }
}

#[test]
fn group_adjustment_is_explicit_and_only_for_identity_gee() {
  for spec in [
    "corr(independent)",
    "corr(exchangeable)",
    "corr(ar1) time(t)",
    "corr(unstructured) time(t)",
    "corr(unstructured) time(t) moments(pooledpivot)",
  ] {
    let base = format!("xtgee y x, family(gaussian) link(identity) id(i) {spec}");
    for (option, adjusted) in [("", false), (" sandwich(Adjusted)", true)] {
      let Command::XtGee { command } = parse_command(&format!("{base}{option}")).unwrap() else {
        panic!()
      };
      assert_eq!(command.adjusted_sandwich, adjusted);
    }
  }
  for spec in [
    "family(poisson) link(log) corr(exchangeable) sandwich(adjusted)",
    "family(gaussian) link(log) corr(independent) sandwich(adjusted)",
    "family(gaussian) link(identity) corr(independent) sandwich()",
    "family(gaussian) link(identity) corr(independent) sandwich",
    "family(gaussian) link(identity) corr(exchangeable) sandwich(cr1)",
    "family(gaussian) link(identity) corr(ar1) time(t) sandwich(adjusted raw)",
    "family(gaussian) link(identity) corr(unstructured) time(t) sandwich(adjusted) sandwich(adjusted)",
  ] {
    assert!(
      parse_command(&format!("xtgee y x, id(i) {spec}")).is_err(),
      "{spec}"
    );
  }
}
