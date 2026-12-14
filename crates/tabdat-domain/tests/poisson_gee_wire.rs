use serde_json::json;
use tabdat_domain::{Command, XtGeeCommand};
#[test]
fn gaussian_command_wire_is_frozen_and_poisson_is_additive() {
  let payload = json!({"command":{"outcome":"y","predictors":["x"],"entity_variable":"id"}});
  let gaussian = json!({"kind":"xt_gee","payload":payload});
  let old: Command = serde_json::from_value(gaussian.clone()).unwrap();
  assert!(matches!(old, Command::XtGee { .. }));
  assert_eq!(serde_json::to_value(&old).unwrap(), gaussian);
  assert_eq!(old.name(), "xtgee");
  let unstructured = Command::XtGee {
    command: XtGeeCommand {
      outcome: "y".into(),
      predictors: vec!["x".into()],
      entity_variable: "id".into(),
      independent: false,
      ar1: false,
      pooled_pivot: false,
      adjusted_sandwich: false,
      covariance: None,
      time_variable: Some("year".into()),
    },
  };
  let unstructured_wire = json!({
    "kind":"xt_gee",
    "payload":{"command":{"outcome":"y","predictors":["x"],"entity_variable":"id","time_variable":"year"}}
  });
  assert_eq!(
    serde_json::to_value(&unstructured).unwrap(),
    unstructured_wire
  );
  assert_eq!(
    serde_json::from_value::<Command>(unstructured_wire).unwrap(),
    unstructured
  );
  let independent = Command::XtGee {
    command: XtGeeCommand {
      outcome: "y".into(),
      predictors: vec!["x".into()],
      entity_variable: "id".into(),
      independent: true,
      ar1: false,
      pooled_pivot: false,
      adjusted_sandwich: false,
      covariance: None,
      time_variable: None,
    },
  };
  let independent_wire = json!({
    "kind":"xt_gee",
    "payload":{"command":{"outcome":"y","predictors":["x"],"entity_variable":"id","independent":true}}
  });
  assert_eq!(
    serde_json::to_value(&independent).unwrap(),
    independent_wire
  );
  assert_eq!(
    serde_json::from_value::<Command>(independent_wire).unwrap(),
    independent
  );
  let new = Command::XtGeePoisson {
    command: XtGeeCommand {
      outcome: "y".into(),
      predictors: vec!["x".into()],
      entity_variable: "id".into(),
      independent: false,
      ar1: false,
      pooled_pivot: false,
      adjusted_sandwich: false,
      covariance: None,
      time_variable: None,
    },
  };
  let wire = json!({"kind":"xt_gee_poisson","payload":payload});
  assert_eq!(serde_json::to_value(&new).unwrap(), wire);
  assert_eq!(serde_json::from_value::<Command>(wire).unwrap(), new);
  assert_eq!(new.name(), "xtgee");
  assert_eq!(new.requirements(), old.requirements());
  assert_eq!(
    serde_json::to_value(tabdat_domain::EstimationFamily::GaussianGee).unwrap(),
    json!("gaussian_gee")
  );
  assert_eq!(
    serde_json::to_value(tabdat_domain::EstimationFamily::PoissonGee).unwrap(),
    json!("poisson_gee")
  );
}

#[test]
fn ar1_command_keeps_a_distinct_opt_in_on_the_gaussian_wire() {
  let wire = json!({
    "kind":"xt_gee",
    "payload":{"command":{"outcome":"y","predictors":["x"],"entity_variable":"id","time_variable":"year","ar1":true}}
  });
  let command: Command = serde_json::from_value(wire.clone()).unwrap();
  assert!(matches!(&command, Command::XtGee { command } if command.ar1 && !command.independent));
  assert_eq!(serde_json::to_value(&command).unwrap(), wire);
}

#[test]
fn positive_pivots_need_an_explicit_wire_request() {
  let wire = json!({"kind":"xt_gee","payload":{"command":{"outcome":"y","predictors":["x"],"entity_variable":"id","time_variable":"period","pooled_pivot":true}}});
  let parsed: Command = serde_json::from_value(wire.clone()).unwrap();
  assert!(matches!(&parsed,Command::XtGee{command} if command.pooled_pivot && !command.ar1));
  assert_eq!(serde_json::to_value(parsed).unwrap(), wire);
}

#[test]
fn adjusted_sandwich_is_omitted_unless_requested() {
  let wire = json!({"kind":"xt_gee","payload":{"command":{"outcome":"y","predictors":["x"],"entity_variable":"id","independent":true,"adjusted_sandwich":true}}});
  let parsed: Command = serde_json::from_value(wire.clone()).unwrap();
  assert!(
    matches!(&parsed,Command::XtGee{command} if command.adjusted_sandwich && !command.pooled_pivot)
  );
  assert_eq!(serde_json::to_value(parsed).unwrap(), wire);
}
