use tabdat_language::{Command, CommandEffect, SurveyStatistic, SvysetCommand, parse_command};

#[test]
fn declarations_prefix_options_and_quoted_identifiers_round_trip() {
  let set = parse_command("SVYSET `PSU[id]` [pweight=`sample weight`], strata(Group)").unwrap();
  assert_eq!(set.name(), "svyset");
  assert_eq!(
    set.effects(),
    &[CommandEffect::Read, CommandEffect::Control]
  );
  let Command::Svyset {
    command: SvysetCommand::Set { design },
  } = &set
  else {
    panic!()
  };
  assert_eq!(
    design.columns().collect::<Vec<_>>(),
    ["PSU[id]", "sample weight", "Group"]
  );
  let query = parse_command("SVY, SUBPOP(`member:group`): MEAN age `Body weight`").unwrap();
  assert_eq!(query.name(), "svy");
  assert_eq!(query.effects(), &[CommandEffect::Read]);
  let Command::Svy { command } = &query else {
    panic!()
  };
  assert_eq!(command.statistic, SurveyStatistic::Mean);
  assert_eq!(command.subpopulation.as_deref(), Some("member:group"));
  assert_eq!(command.variables, ["age", "Body weight"]);
  let fpc_set = parse_command("svyset psu [pweight=w], fpc(n) strata(h)").unwrap();
  let Command::Svyset {
    command: SvysetCommand::Set { design: fpc_design },
  } = &fpc_set
  else {
    panic!()
  };
  assert_eq!(fpc_design.strata.as_deref(), Some("h"));
  assert_eq!(fpc_design.fpc.as_deref(), Some("n"));
  for cmd in [
    set,
    fpc_set,
    query,
    parse_command("svy: total y").unwrap(),
    parse_command("svyset cluster [pweight=w]").unwrap(),
    parse_command("svyset psu [pweight=w], fpc(n)").unwrap(),
    parse_command("svyset").unwrap(),
    parse_command("svyset, clear").unwrap(),
  ] {
    let v = serde_json::to_value(&cmd).unwrap();
    assert_eq!(v["kind"], cmd.name());
    assert_eq!(serde_json::from_value::<Command>(v).unwrap(), cmd);
  }
}

#[test]
fn reject_conflicting_roles_unknown_estimators_non_domains_and_partial_designs() {
  for cmd in [
    "svyset psu",
    "svyset [pweight=w]",
    "svyset psu [aweight=w]",
    "svyset psu [pweight=3]",
    "svyset psu [pweight=w",
    "svyset psu [pweight=w] , strata(w)",
    "svyset u [pweight=U]",
    "svyset u [pweight=w], strata(h) strata(i)",
    "svyset u [pweight=w], fpc(n) fpc(m)",
    "svyset u [pweight=w], fpc(w)",
    "svyset u [pweight=w], clear",
    "svyset, singleunit(centered)",
    "svyset, clear strata(x)",
    "svy",
    "svy:",
    "svy: total",
    "svy: mean x X",
    "svy: mean y if x==1",
    "svy,subpop(1): mean x",
    "svy,subpop(a) subpop(b): total y",
    "svy: mean y, robust",
    "svy: mean y, level(80)",
    "svy: sd y",
    "svy: regress",
    "svy: regress y",
    "svy: regress y Y",
    "svy: regress y x X",
    "svy: regress y i.x",
    "svy: regress y x, robust",
    "svy: proportion y",
    "svy: logit y",
    "svy: logistic y i.x",
    "svy: probit y x X",
    "svy: probit y x, vce(robust)",
    "svy: logit y x if keep",
    "svy: probit y x IN first",
    "svy: logistic y x, or",
  ] {
    assert!(parse_command(cmd).is_err(), "{cmd}");
  }
  let variables = (0..33)
    .map(|i| format!("x{i}"))
    .collect::<Vec<_>>()
    .join(" ");
  assert!(parse_command(&format!("svy: mean {variables}")).is_err());
}

#[test]
fn regression_prefix_keeps_order_and_round_trips_separately_from_summaries() {
  let query = parse_command("SVY, subpop(`s:a`): Regress `Y score` W age").unwrap();
  assert_eq!(query.name(), "svy");
  assert_eq!(query.effects(), &[CommandEffect::Read]);
  let Command::SvyRegress { command } = &query else {
    panic!()
  };
  assert_eq!(command.outcome, "Y score");
  assert_eq!(command.predictors, ["W", "age"]);
  assert_eq!(command.subpopulation.as_deref(), Some("s:a"));
  let v = serde_json::to_value(&query).unwrap();
  assert_eq!(v["kind"], "svy_regress");
  assert_eq!(serde_json::from_value::<Command>(v).unwrap(), query);
  let query = parse_command("svy: regress y x").unwrap();
  assert!(matches!(query,Command::SvyRegress{command} if command.subpopulation.is_none()));
}

#[test]
fn binary_survey_models_share_design_syntax_and_keep_the_reporting_scale() {
  assert!(parse_command("svy: logit y `if` `in`").is_ok());
  for estimator in ["logit", "logistic", "probit"] {
    let query = parse_command(&format!(
      "SVY, Subpop(`age:group`): {} `y flag` z a",
      estimator.to_uppercase()
    ))
    .unwrap();
    assert_eq!(query.name(), "svy");
    assert_eq!(query.effects(), &[CommandEffect::Read]);
    let Command::SvyGlm { command, .. } = &query else {
      panic!()
    };
    assert_eq!(command.subpopulation.as_deref(), Some("age:group"));
    assert_eq!(command.outcome, "y flag");
    assert_eq!(command.predictors, ["z", "a"]);
    let v = serde_json::to_value(&query).unwrap();
    assert_eq!(v["kind"], "svy_glm");
    assert_eq!(v["payload"]["model"], estimator);
    assert_eq!(serde_json::from_value::<Command>(v).unwrap(), query);
  }
}

#[test]
fn survey_poisson_and_conditional_mean_options_have_distinct_wire_kinds() {
  use tabdat_language::{PredictKind, SurveyGlm};
  let q = parse_command("svy, subpop(keep): Poisson visits age sex").unwrap();
  assert!(
    matches!(&q, Command::SvyGlm{model:SurveyGlm::Poisson,command}
    if command.outcome=="visits" && command.predictors==["age","sex"] && command.subpopulation.as_deref()==Some("keep"))
  );
  assert_eq!(
    serde_json::from_value::<Command>(serde_json::to_value(&q).unwrap()).unwrap(),
    q
  );
  for (suffix, kind, bounds) in [
    ("mu", PredictKind::FittedCountMean, false),
    ("mu se", PredictKind::FittedCountMeanStandardError, false),
    ("se mu", PredictKind::FittedCountMeanStandardError, false),
    ("mu interval level(90)", PredictKind::FittedCountMean, true),
    ("n interval", PredictKind::MeanCount, true),
  ] {
    let q = parse_command(&format!("predict response, {suffix}")).unwrap();
    let Command::Predict { command } = &q else {
      panic!()
    };
    assert_eq!(command.kind, kind);
    assert_eq!(command.interval, bounds);
    let wire = serde_json::to_value(kind).unwrap();
    assert_eq!(
      wire,
      match kind {
        PredictKind::MeanCount => "mean_count",
        PredictKind::FittedCountMean => "fitted_count_mean",
        PredictKind::FittedCountMeanStandardError => "fitted_count_mean_standard_error",
        _ => unreachable!(),
      }
    );
    assert_eq!(
      serde_json::from_value::<Command>(serde_json::to_value(&q).unwrap()).unwrap(),
      q
    );
  }
  for line in [
    "svy: poisson y",
    "svy: poisson y x, robust",
    "svy: poisson y x if member",
    "svy: poisson y x, offset(o)",
    "predict y, mu(1)",
    "predict y, mu mu",
    "predict y, mu n",
    "predict y, mu pr",
    "predict y, mu xb",
    "predict y, mu se interval",
    "predict y, mu level(90)",
    "predict y, mu outcome(1)",
    "predict y, mu equation(y)",
  ] {
    assert!(parse_command(line).is_err(), "{line}");
  }
}
