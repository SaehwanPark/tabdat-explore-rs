use tabdat_domain::Command;
use tabdat_language::parse_command;
#[test]
fn bootstrap_requires_explicit_exact_seed_and_bounded_iid_ols_options() {
  let Command::Bootstrap { command } =
    parse_command("bootstrap `my y` x, seed(18446744073709551615) reps(40) noconstant").unwrap()
  else {
    panic!("bootstrap")
  };
  assert_eq!(command.seed, u64::MAX);
  assert_eq!(command.replications, 40);
  assert!(!command.regression.include_intercept);
  assert_eq!(command.regression.outcome, "my y");
  for text in [
    "bootstrap y x",
    "bootstrap y x, seed(-1)",
    "bootstrap y x, seed(18446744073709551616)",
    "bootstrap y x, seed(1.5)",
    "bootstrap y x, seed(1) seed(2)",
    "bootstrap y x, seed(1) reps(1)",
    "bootstrap y x, seed(1) reps(5001)",
    "bootstrap y x, seed(1) reps(2.5)",
    "bootstrap y x, seed(1) robust",
    "bootstrap y x, seed(1) cluster(id other)",
    "bootstrap y x, seed(1) cluster(1)",
    "bootstrap y x, seed(1) cluster(id) cluster(id)",
    "bootstrap y x if x>0, seed(1)",
    "bootstrap y x, seed(1) noconstant(true)",
  ] {
    assert!(parse_command(text).is_err(), "{text}");
  }
}

#[test]
fn whole_cluster_option_uses_one_exact_identifier() {
  let Command::Bootstrap { command } =
    parse_command("bootstrap y x, seed(7) cluster(`unit key`)").unwrap()
  else {
    panic!("bootstrap")
  };
  assert_eq!(
    command.regression.cluster_variable.as_deref(),
    Some("unit key")
  );
}

#[test]
fn joint_quantiles_are_ordered_bounded_and_keep_exact_seed_spelling() {
  let Command::QuantileBootstrap { command } = parse_command(
    "bootstrap y x, quantiles(.05 .25 .5 .75 .95) seed(18446744073709551615) reps(40) noconstant",
  )
  .unwrap() else {
    panic!("joint quantiles")
  };
  assert_eq!(command.quantiles, [".05", ".25", ".5", ".75", ".95"]);
  assert_eq!(command.bootstrap.seed, u64::MAX);
  assert!(!command.bootstrap.regression.include_intercept);
  assert!(matches!(
    parse_command("bootstrap y x, quantiles(.5) seed(7)").unwrap(),
    Command::QuantileBootstrap { .. }
  ));
  let Command::QuantileBootstrap { command } =
    parse_command("bootstrap y x, quantiles(.25 .75) cluster(id) seed(7)").unwrap()
  else {
    panic!("clustered joint quantiles")
  };
  assert_eq!(
    command.bootstrap.regression.cluster_variable.as_deref(),
    Some("id")
  );
  for text in [
    "bootstrap y x, quantiles(.5 .5) seed(7)",
    "bootstrap y x, quantiles(.9 .1) seed(7)",
    "bootstrap y x, quantiles(.01 .5) seed(7)",
    "bootstrap y x, quantiles() seed(7)",
    "bootstrap y x, quantiles(x) seed(7)",
    "bootstrap y x, quantiles(.5)",
    "bootstrap y x, quantiles(.5) quantiles(.9) seed(7)",
  ] {
    assert!(parse_command(text).is_err(), "{text}");
  }
}

#[test]
fn contrast_requires_one_exact_coefficient_and_two_quantiles() {
  let Command::QuantileBootstrap { command } =
    parse_command("bootstrap y `my x`, quantiles(.25 .75) contrast(`my x`) seed(7)").unwrap()
  else {
    panic!("contrast")
  };
  assert_eq!(command.contrast.as_deref(), Some("my x"));
  let Command::QuantileBootstrap { command } =
    parse_command("bootstrap y x, quantiles(.25 .75) seed(7)").unwrap()
  else {
    panic!("old command")
  };
  let mut wire = serde_json::to_value(&command).unwrap();
  assert!(wire.get("contrast").is_none());
  let old: tabdat_domain::QuantileBootstrapCommand = serde_json::from_value(wire.clone()).unwrap();
  assert_eq!(old, command);
  wire["contrast"] = serde_json::Value::Null;
  assert_eq!(
    serde_json::from_value::<tabdat_domain::QuantileBootstrapCommand>(wire).unwrap(),
    command
  );
  for text in [
    "bootstrap y x, contrast(x) seed(7)",
    "bootstrap y x, quantiles(.5) contrast(x) seed(7)",
    "bootstrap y x, quantiles(.25 .5 .75) contrast(x) seed(7)",
    "bootstrap y x, quantiles(.25 .75) contrast(x z) seed(7)",
    "bootstrap y x, quantiles(.25 .75) contrast(1) seed(7)",
    "bootstrap y x, quantiles(.25 .75) contrast seed(7)",
    "bootstrap y x, quantiles(.25 .75) contrast(x) contrast(x) seed(7)",
  ] {
    assert!(parse_command(text).is_err(), "{text}");
  }
  let Command::QuantileBootstrap { command } =
    parse_command("bootstrap y x, quantiles(.25 .75) contrast(x) cluster(g) seed(7)").unwrap()
  else {
    panic!("clustered coefficient contrast")
  };
  assert_eq!(command.contrast.as_deref(), Some("x"));
  assert_eq!(
    command.bootstrap.regression.cluster_variable.as_deref(),
    Some("g")
  );
}

#[test]
fn qregplot_parses_selected_slope_and_pointwise_band_workflow() {
  let Command::QregPlot { command } = parse_command(
    "qregplot lnmed lntotal age, coefficient(lntotal) quantiles(.05 .1 .5 .9 .95) seed(10101) reps(200) saving(\"qreg bands.svg\") noopen title(\"Slope as quantile varies\")",
  )
  .unwrap()
  else {
    panic!("qregplot")
  };
  assert_eq!(command.bootstrap.regression.outcome, "lnmed");
  assert_eq!(command.bootstrap.regression.predictors, ["lntotal", "age"]);
  assert_eq!(command.coefficient, "lntotal");
  assert_eq!(command.quantiles, [".05", ".1", ".5", ".9", ".95"]);
  assert_eq!(command.bootstrap.seed, 10101);
  assert_eq!(command.bootstrap.replications, 200);
  assert_eq!(command.saving.as_deref(), Some("qreg bands.svg"));
  assert!(!command.open_artifact);
  assert_eq!(command.title.as_deref(), Some("Slope as quantile varies"));

  for text in [
    "qregplot y x, coefficient(x) quantiles(.5 .9) saving(a.svg) noopen",
    "qregplot y x, coefficient(x) quantiles(.5 .9) seed(7) noopen",
    "qregplot y x, coefficient(x) quantiles(.5 .9) seed(7) saving(a.svg)",
    "qregplot y x, coefficient(z) quantiles(.5 .9) seed(7)",
    "qregplot y x, coefficient(x) quantiles(.5 .9) seed(7) seed(8)",
    "qregplot y x, coefficient(x) quantiles(.5 .9) seed(7) reps(1)",
    "qregplot y x, coefficient(x) quantiles(.5 .9) seed(7) cluster(id)",
    "qregplot y x, coefficient(x) quantiles(.5) seed(7)",
    "qregplot y x, coefficient(x) quantiles(.9 .5) seed(7)",
    "qregplot y x, coefficient(x) quantiles(.5 .95) seed(7) noopen(true)",
  ] {
    assert!(parse_command(text).is_err(), "{text}");
  }
}

#[test]
fn coefdraws_is_an_explicit_ols_table_write_with_one_valid_name() {
  use tabdat_domain::CommandEffect::{Read, Write};
  for extra in ["", "cluster(id)", "cluster(id) noconstant"] {
    let base = format!("bootstrap y x, seed(33) reps(20) {extra}");
    let plain = parse_command(&base).unwrap();
    assert_eq!(plain.effects(), &[Read]);
    let parsed = parse_command(&format!("{base} coefdraws(fits_2)")).unwrap();
    assert_eq!(parsed.name(), "bootstrap");
    assert_eq!(parsed.effects(), &[Read, Write]);
    let json = serde_json::to_string(&parsed).unwrap();
    assert_eq!(serde_json::from_str::<Command>(&json).unwrap(), parsed);
    let Command::BootstrapDraws {
      command,
      table_name,
    } = parsed
    else {
      panic!()
    };
    assert_eq!(table_name, "fits_2");
    assert_eq!(plain, Command::Bootstrap { command });
  }
  for invalid in [
    "coefdraws",
    "coefdraws()",
    "coefdraws(active)",
    "coefdraws(__tabdat_x)",
    "coefdraws(2)",
    "coefdraws(a b)",
    "coefdraws(a) coefdraws(b)",
    "coefdraws(a) model(poisson) cluster(g)",
    "coefdraws(a) model(psmatch) nearest",
    "coefdraws(a) model(gaussian_ar1_gee) cluster(g)",
  ] {
    assert!(
      parse_command(&format!("bootstrap y x, seed(1) {invalid}")).is_err(),
      "{invalid}"
    );
  }
}

#[test]
fn gaussian_pair_draws_add_one_named_write_without_changing_legacy_wire_format() {
  use tabdat_domain::CommandEffect::{Read, Write};
  for suffix in [
    "model(gaussian_ar1_gee) time(year)",
    "model(gaussian_exchangeable_gee)",
  ] {
    let base = format!("bootstrap y x, seed(1) cluster(g) {suffix}");
    let plain = parse_command(&base).unwrap();
    assert_eq!(plain.effects(), &[Read]);
    let old = serde_json::to_value(&plain).unwrap();
    assert!(!old.to_string().contains("draw_table"));
    assert_eq!(
      serde_json::from_value::<Command>(old.clone()).unwrap(),
      plain
    );
    let table = parse_command(&format!("{base} coefdraws(pairs)")).unwrap();
    assert_eq!(table.effects(), &[Read, Write]);
    assert_eq!(table.name(), "bootstrap");
    let mut written = serde_json::to_value(&table).unwrap();
    assert_eq!(
      serde_json::from_value::<Command>(written.clone()).unwrap(),
      table
    );
    assert_eq!(
      written["payload"]["command"]
        .as_object_mut()
        .unwrap()
        .remove("draw_table")
        .unwrap(),
      "pairs"
    );
    assert_eq!(written, old);
    for invalid in [
      "coefdraws(active)",
      "coefdraws(a) coefdraws(b)",
      "coefdraws(a) quantiles(.5)",
    ] {
      assert!(parse_command(&format!("{base} {invalid}")).is_err());
    }
  }
}

#[test]
fn quantile_coefdraws_is_an_explicit_write_and_plain_wire_is_unchanged() {
  use tabdat_domain::CommandEffect::{Read, Write};
  for options in [
    "quantiles(.5)",
    "quantiles(.25 .75) contrast(x) cluster(g)",
    "quantiles(.25 .5 .75) noconstant",
  ] {
    let plain = format!("bootstrap y x, seed(10) {options}");
    let command = parse_command(&plain).unwrap();
    assert_eq!(command.effects(), &[Read]);
    let old = serde_json::to_value(&command).unwrap();
    assert!(!old.to_string().contains("draw_table"));
    assert_eq!(
      command,
      serde_json::from_value::<Command>(old.clone()).unwrap()
    );
    let saved = parse_command(&format!("{plain} coefdraws(pairs)")).unwrap();
    assert_eq!(saved.effects(), &[Read, Write]);
    assert_eq!(saved.name(), "bootstrap");
    let mut wire = serde_json::to_value(&saved).unwrap();
    assert_eq!(
      saved,
      serde_json::from_value::<Command>(wire.clone()).unwrap()
    );
    assert_eq!(
      wire["payload"]["command"]
        .as_object_mut()
        .unwrap()
        .remove("draw_table")
        .unwrap(),
      "pairs"
    );
    assert_eq!(wire, old);
    for invalid in ["active", "__tabdat_x", "a b", "a) coefdraws(b", ""] {
      assert!(parse_command(&format!("{plain} coefdraws({invalid})")).is_err());
    }
  }
}

#[test]
fn qregplot_retains_legacy_shape_and_accepts_explicit_paired_band_options() {
  let prefix = "qregplot y x, coefficient(x) quantiles(.25 .75) seed(7) saving(\"x.svg\") noopen";
  let parsed = parse_command(prefix).unwrap();
  let bytes = serde_json::to_string(&parsed).unwrap();
  assert!(!bytes.contains("simultaneous"));
  assert_eq!(serde_json::from_str::<Command>(&bytes).unwrap(), parsed);
  for suffix in ["simultaneous", "cluster(id)", "cluster(id) simultaneous"] {
    let cmd = parse_command(&format!("{prefix} {suffix}")).unwrap();
    let bytes = serde_json::to_string(&cmd).unwrap();
    assert_eq!(serde_json::from_str::<Command>(&bytes).unwrap(), cmd);
    let Command::QregPlot { command } = cmd else {
      panic!()
    };
    assert_eq!(command.simultaneous, suffix.contains("simultaneous"));
    let key = suffix.contains("cluster").then_some("id");
    assert_eq!(
      command.bootstrap.regression.cluster_variable.as_deref(),
      key
    );
  }
  for suffix in [
    "simultaneous(1)",
    "simultaneous simultaneous",
    "cluster()",
    "cluster(a b)",
    "cluster(g) cluster(h)",
    "cluster",
    "robust",
  ] {
    assert!(
      parse_command(&format!("{prefix} {suffix}")).is_err(),
      "{suffix}"
    );
  }
}

#[test]
fn pooled_pivot_gee_requires_explicit_diagnose_and_rejects_inferential_options() {
  let base = "bootstrap Y X z, model(gaussian_pooled_pivot_gee)";
  let options = "diagnose cluster(Person) time(Year) seed(18446744073709551615)";
  let parsed = parse_command(&format!("{base} {options}")).unwrap();
  let Command::PooledPivotStability { command } = &parsed else {
    panic!()
  };
  assert_eq!(command.seed, u64::MAX);
  assert_eq!(command.replications, 200);
  assert_eq!(command.entity_variable, "Person");
  assert_eq!(command.time_variable, "Year");
  assert_eq!(command.outcome, "Y");
  assert_eq!(command.predictors, ["X", "z"]);
  assert_eq!(parsed.name(), "bootstrap");
  assert_eq!(parsed.effects(), &[tabdat_domain::CommandEffect::Read]);
  assert_eq!(
    parsed.requirements(),
    parse_command("bootstrap Y X z, model(gaussian_ar1_gee) cluster(Person) time(Year) seed(1)")
      .unwrap()
      .requirements()
  );
  assert_eq!(
    serde_json::from_str::<Command>(&serde_json::to_string(&parsed).unwrap()).unwrap(),
    parsed
  );
  for b in [2, 500] {
    assert!(parse_command(&format!("{base} {options} reps({b})")).is_ok());
  }
  for bad in [
    "diagnose",
    "diagnose(1)",
    "reps(501)",
    "reps(1)",
    "noconstant",
    "coefdraws(x)",
    "quantiles(.5)",
    "contrast(z)",
    "cluster(y)",
    "time(z)",
    "seed(1)",
  ] {
    assert!(
      parse_command(&format!("{base} {options} {bad}")).is_err(),
      "{bad}"
    );
  }
  for missing in options.split_whitespace() {
    assert!(
      parse_command(&format!("{base} {}", options.replace(missing, ""))).is_err(),
      "{missing}"
    );
  }
  for wrong in [
    "",
    "model(gaussian_ar1_gee)",
    "model(gaussian_exchangeable_gee)",
    "model(poisson)",
  ] {
    assert!(
      parse_command(&format!(
        "bootstrap y x, {wrong} diagnose cluster(id) seed(1)"
      ))
      .is_err()
    );
  }
}
