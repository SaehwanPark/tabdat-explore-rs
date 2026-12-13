#![forbid(unsafe_code)]

use tabdat_domain::*;

#[test]
fn domain_exchange_is_versioned_and_lossless() {
  let command = Command::Head {
    limit: RowLimit::new("00000000000000000000000005").unwrap(),
  };
  let value = serde_json::to_value(DomainEnvelope::new(command.clone())).unwrap();
  assert_eq!(
    value,
    serde_json::json!({"schema_version": 1, "data": {"kind": "head", "payload": {"limit": "5"}}})
  );
  assert_eq!(
    serde_json::from_value::<DomainEnvelope<Command>>(value)
      .unwrap()
      .data,
    command
  );
  assert_eq!(
    serde_json::to_value(DomainEnvelope::new(ExecutionResult::Count(CountResult {
      row_count: 7
    })))
    .unwrap(),
    serde_json::json!({"schema_version":1,"data":{"kind":"count","payload":{"row_count":7}}})
  );
  assert!(
    serde_json::from_str::<DomainEnvelope<Command>>(
      r#"{"schema_version":2,"data":{"kind":"count"}}"#
    )
    .is_err()
  );
  assert!(serde_json::from_str::<RowLimit>(r#""-1""#).is_err());
  for cell in [
    CellValue::SignedInteger(i128::MIN),
    CellValue::UnsignedInteger(u128::MAX),
    CellValue::Decimal {
      width: 38,
      scale: 8,
      value: i128::MIN,
    },
    CellValue::Bytes(vec![0xff, 0x00]),
  ] {
    let json = serde_json::to_string(&cell).unwrap();
    assert_eq!(serde_json::from_str::<CellValue>(&json).unwrap(), cell);
  }
}

#[test]
fn old_states_default_missing_report_registry_and_unknown_estimator_without_guessing() {
  let empty = serde_json::to_value(ExecutionState::default()).unwrap();
  assert!(empty.get("stored_estimates").is_none());
  let decoded: ExecutionState = serde_json::from_value(empty).unwrap();
  assert!(decoded.stored_estimates.is_empty());
  let problem = tabdat_stats::EstimationProblem::new(
    "y",
    vec!["x".into()],
    vec![1.0, 3.0, 2.0, 5.0],
    vec![vec![0.0], vec![1.0], vec![2.0], vec![3.0]],
  )
  .unwrap();
  let state = LinearRegressionState {
    estimator: Some("ols".into()),
    weight_variable: None,
    outcome: "y".into(),
    predictors: vec!["x".into()],
    predictor_design: problem.design_matrix.clone(),
    include_intercept: true,
    design_terms: Vec::new(),
    result: tabdat_stats::fit_least_squares(&problem).unwrap(),
  };
  let mut old = serde_json::to_value(state).unwrap();
  old.as_object_mut().unwrap().remove("estimator");
  let decoded: LinearRegressionState = serde_json::from_value(old.clone()).unwrap();
  assert_eq!(decoded.estimator, None);
  assert_eq!(decoded.weight_variable, None);
  assert_eq!(serde_json::to_value(decoded).unwrap(), old);
  for (request, effect) in [
    (EstimatesCommand::Store("a".into()), CommandEffect::Control),
    (
      EstimatesCommand::Table(vec!["a".into()]),
      CommandEffect::Read,
    ),
    (
      EstimatesCommand::Drop(vec!["a".into()]),
      CommandEffect::Control,
    ),
  ] {
    let command = Command::Estimates { command: request };
    assert_eq!(command.name(), "estimates");
    assert!(command.requirements().is_empty());
    assert_eq!(command.effects(), &[effect]);
  }
}

#[test]
fn binary_factor_design_state_roundtrips_and_legacy_state_defaults_terms() {
  let response = (0..90)
    .map(|index| f64::from(u8::from((index * 7 + index / 3 * 5) % 11 < 5)))
    .collect::<Vec<_>>();
  let design = (0..90)
    .map(|index| {
      let level = index % 3;
      let x = ((index * 7 % 13) as f64 - 6.0) / 4.0;
      vec![
        x,
        f64::from(u8::from(level == 1)),
        f64::from(u8::from(level == 2)),
      ]
    })
    .collect::<Vec<_>>();
  let problem = tabdat_stats::EstimationProblem::new(
    "y",
    vec!["x".into(), "region_North".into(), "region_West".into()],
    response,
    design,
  )
  .unwrap();
  let result = tabdat_stats::fit_binary_logit(&problem).unwrap();
  let state = BinaryLogitState {
    problem,
    result,
    design_terms: vec![
      LinearDesignTerm::Continuous { name: "x".into() },
      LinearDesignTerm::Factor {
        variable: "region".into(),
        reference: Some("East".into()),
        levels: vec![
          LinearFactorLevel::Text {
            label: "East".into(),
          },
          LinearFactorLevel::Text {
            label: "North".into(),
          },
          LinearFactorLevel::Text {
            label: "West".into(),
          },
        ],
      },
    ],
    interaction_source_values: Vec::new(),
  };
  let wire = serde_json::to_value(&state).unwrap();
  assert_eq!(
    serde_json::from_value::<BinaryLogitState>(wire.clone()).unwrap(),
    state
  );

  let mut legacy_wire = wire;
  legacy_wire.as_object_mut().unwrap().remove("design_terms");
  let legacy = serde_json::from_value::<BinaryLogitState>(legacy_wire).unwrap();
  assert!(legacy.design_terms.is_empty());
}

#[test]
fn binary_interaction_state_roundtrips_source_values_and_defaults_legacy_field() {
  let x = (0..90)
    .map(|index| ((index as f64) * 0.37).sin())
    .collect::<Vec<_>>();
  let z = (0..90)
    .map(|index| ((index as f64) * 0.23).cos())
    .collect::<Vec<_>>();
  let response = (0..90)
    .map(|index| f64::from(u8::from((index * 37 + index / 3 * 5) % 101 < 50)))
    .collect::<Vec<_>>();
  let problem = tabdat_stats::EstimationProblem::new(
    "y",
    vec!["x__interaction__z".into()],
    response,
    x.iter()
      .zip(&z)
      .map(|(first, second)| vec![first * second])
      .collect(),
  )
  .unwrap();
  let result = tabdat_stats::fit_binary_logit(&problem).unwrap();
  let state = BinaryLogitState {
    problem,
    result,
    design_terms: vec![LinearDesignTerm::ContinuousInteraction {
      first: "x".into(),
      second: "z".into(),
    }],
    interaction_source_values: vec![BinaryInteractionSourceValues {
      first: "x".into(),
      second: "z".into(),
      first_values: x,
      second_values: z,
    }],
  };
  let wire = serde_json::to_value(&state).unwrap();
  assert_eq!(
    serde_json::from_value::<BinaryLogitState>(wire.clone()).unwrap(),
    state
  );

  let mut legacy_wire = wire;
  legacy_wire
    .as_object_mut()
    .unwrap()
    .remove("interaction_source_values");
  let legacy = serde_json::from_value::<BinaryLogitState>(legacy_wire).unwrap();
  assert!(legacy.interaction_source_values.is_empty());
}

#[test]
fn legacy_poisson_placeholder_and_owned_executable_fit_have_distinct_roundtrippable_tags() {
  let problem = tabdat_stats::EstimationProblem::new(
    "y",
    vec![],
    vec![0., 1., 2., 4., 0., 3.],
    vec![vec![]; 6],
  )
  .unwrap();
  let linear = tabdat_stats::fit_least_squares(&problem).unwrap();
  let legacy = EstimationState::Poisson(ModelState {
    model: tabdat_stats::PostEstimationModel::from_least_squares(&linear),
    sample: tabdat_stats::EstimationSample::new((0..6).collect(), 6, 0, None, None).unwrap(),
    outcome: "y".into(),
    predictors: vec![],
  });
  let owned = EstimationState::PoissonFit(Box::new(PoissonFitState {
    result: tabdat_stats::fit_poisson(&problem, false).unwrap(),
    problem,
  }));
  for (state, tag) in [(legacy, "poisson"), (owned, "poisson_fit")] {
    assert_eq!(state.family(), EstimationFamily::Poisson);
    assert!(state.linear().is_none());
    let wire = serde_json::to_value(&state).unwrap();
    assert_eq!(wire["family"], tag);
    assert_eq!(
      serde_json::from_value::<EstimationState>(wire).unwrap(),
      state
    );
  }
}

#[test]
fn legacy_negative_binomial_and_owned_nb2_fit_remain_distinct_on_wire() {
  let problem = tabdat_stats::EstimationProblem::new(
    "y",
    vec![],
    vec![0., 0., 0., 1., 3., 10.],
    vec![vec![]; 6],
  )
  .unwrap();
  let linear = tabdat_stats::fit_least_squares(&problem).unwrap();
  let legacy = EstimationState::NegativeBinomial(ModelState {
    model: tabdat_stats::PostEstimationModel::from_least_squares(&linear),
    sample: tabdat_stats::EstimationSample::new((0..6).collect(), 6, 0, None, None).unwrap(),
    outcome: "y".into(),
    predictors: vec![],
  });
  let owned = EstimationState::NegativeBinomialFit(Box::new(NegativeBinomialFitState {
    result: tabdat_stats::fit_nb2(&problem, false).unwrap(),
    problem,
  }));
  for (state, tag) in [
    (legacy, "negative_binomial"),
    (owned, "negative_binomial_fit"),
  ] {
    assert_eq!(state.family(), EstimationFamily::NegativeBinomial);
    assert!(state.linear().is_none());
    let wire = serde_json::to_value(&state).unwrap();
    assert_eq!(wire["family"], tag);
    assert_eq!(
      serde_json::from_value::<EstimationState>(wire).unwrap(),
      state
    );
  }
}

#[test]
fn legacy_nonlinear_and_owned_nls_keep_distinct_roundtrippable_tags() {
  use tabdat_stats::{EstimationProblem, EstimationSample, NlsExpression, NlsModel};
  let response = vec![1.0, 2.0, 3.0, 4.0];
  let sample = EstimationSample::all_retained(4);
  let problem = EstimationProblem::new("y", vec![], response.clone(), vec![vec![]; 4]).unwrap();
  let linear = tabdat_stats::fit_least_squares(&problem).unwrap();
  let legacy = EstimationState::Nonlinear(ModelState {
    model: tabdat_stats::PostEstimationModel::from_least_squares(&linear),
    sample: sample.clone(),
    outcome: "y".into(),
    predictors: vec![],
  });
  let model = NlsModel {
    outcome: "y".into(),
    parameter_names: vec!["a".into()],
    predictor_names: vec![],
    expression: NlsExpression::Parameter(0),
  };
  let result =
    tabdat_stats::fit_nls(&model, &response, &vec![vec![]; 4], &[1.0], &sample, false).unwrap();
  let owned = EstimationState::NonlinearFit(Box::new(result.clone()));
  assert!(
    serde_json::to_value(&result)
      .unwrap()
      .get("gaussian")
      .is_none()
  );
  let ml =
    tabdat_stats::fit_gaussian_nls(&model, &response, &vec![vec![]; 4], &[1.0], &sample, true)
      .unwrap();
  let gaussian = EstimationState::NonlinearFit(Box::new(ml));
  for (state, tag) in [
    (legacy, "nonlinear"),
    (owned, "nonlinear_fit"),
    (gaussian, "nonlinear_fit"),
  ] {
    assert_eq!(state.family(), EstimationFamily::Nonlinear);
    assert!(state.linear().is_none());
    let wire = serde_json::to_value(&state).unwrap();
    assert_eq!(wire["family"], tag);
    assert_eq!(
      serde_json::from_value::<EstimationState>(wire).unwrap(),
      state
    );
  }
  let wire = serde_json::to_value(ExecutionResult::Nl(Box::new(result))).unwrap();
  assert_eq!(wire["kind"], "nl");
  assert!(matches!(
    serde_json::from_value::<ExecutionResult>(wire).unwrap(),
    ExecutionResult::Nl(_)
  ));
}

#[test]
fn state_has_one_optional_model_and_panel_contract() {
  let mut state = ExecutionState::default();
  assert!(state.estimation.is_none());
  assert!(state.active_dataset.is_none());
  let panel = PanelMetadata::new("id", "time").unwrap();
  assert_eq!(panel.id_variable(), "id");
  assert!(PanelMetadata::new("id", "id").is_err());
  assert!(
    serde_json::from_str::<PanelMetadata>(r#"{"id_variable":"id","time_variable":"id"}"#).is_err()
  );
  state.panel = Some(panel);
  let json = serde_json::to_string(&DomainEnvelope::new(state.clone())).unwrap();
  assert_eq!(
    serde_json::from_str::<DomainEnvelope<ExecutionState>>(&json)
      .unwrap()
      .data,
    state
  );
}

#[test]
fn scalar_nonfinite_values_are_not_confused_with_null() {
  for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, -0.0] {
    let wire = serde_json::to_string(&CellValue::Float(value)).unwrap();
    let CellValue::Float(decoded) = serde_json::from_str(&wire).unwrap() else {
      panic!("lost float tag")
    };
    if value.is_nan() {
      assert!(decoded.is_nan());
    } else {
      assert_eq!(decoded.to_bits(), value.to_bits());
    }
  }
}

#[test]
fn located_errors_keep_typed_sources_and_versioned_diagnostics() {
  use std::error::Error;
  let error = TabDatError::from(RuntimeError::ScriptError(ScriptError::new(
    "job.td", 7, "failed",
  )));
  assert!(error.source().is_some());
  let diagnostic = Diagnostic::from(&error);
  assert_eq!(diagnostic.category, ErrorCategory::Script);
  assert_eq!(diagnostic.line, Some(7));
  assert_eq!(diagnostic.message, "job.td:7: failed");
  let wire = serde_json::to_string(&DomainEnvelope::new(diagnostic.clone())).unwrap();
  assert_eq!(
    serde_json::from_str::<DomainEnvelope<Diagnostic>>(&wire)
      .unwrap()
      .data,
    diagnostic
  );
}

#[test]
fn effects_and_capabilities_are_typed_and_recursive() {
  let sql = Command::Sql {
    command: SqlCommand {
      query: "select 1".into(),
      into: None,
    },
  };
  // SQL is conservatively read/write at the command level, matching Python discovery.
  assert_eq!(sql.effects(), &[CommandEffect::Read, CommandEffect::Write]);
  assert_eq!(
    Command::Help { topic: None }.requirements(),
    Vec::<Capability>::new()
  );
  let child = Command::BayesPrefix {
    command: BayesPrefixCommand {
      command: Box::new(Command::Regress {
        command: RegressCommand {
          outcome: "y".into(),
          predictors: vec!["x".into()],
          estimator: RegressEstimator::Ols,
          robust: false,
          cluster_variable: None,
          include_intercept: true,
          weight_variable: None,
        },
      }),
      draws: None,
      burnin: None,
      chains: None,
      thin: None,
      seed: None,
      priors: vec![],
    },
  };
  assert!(child.requirements().contains(&Capability::Bayesian));
  assert!(child.requirements().contains(&Capability::Data));
  assert_eq!(child.name(), "bayes");
}
