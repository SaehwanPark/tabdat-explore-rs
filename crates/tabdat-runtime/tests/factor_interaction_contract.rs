use tabdat_domain::{CellValue, ExecutionResult};
use tabdat_language::parse_command;
use tabdat_runtime::Session;

const DESIGN: &str = "ib(West).region##c.x i.region##c.treated i.region##i.period";
const NAMES: [&str; 12] = [
  "intercept",
  "region_East",
  "region_North",
  "x",
  "region_East__interaction__x",
  "region_North__interaction__x",
  "treated",
  "region_East__interaction__treated",
  "region_North__interaction__treated",
  "period_1",
  "region_East__interaction__period_1",
  "region_North__interaction__period_1",
];

fn run(session: &mut Session, text: &str) -> ExecutionResult {
  session
    .execute(parse_command(text).unwrap())
    .unwrap_or_else(|e| panic!("{text}: {e}"))
}

fn load() -> Session {
  let mut session = Session::new();
  run(
    &mut session,
    concat!(
      "use \"",
      env!("CARGO_MANIFEST_DIR"),
      "/../../examples/binary-factor-design/binary_factor_data.csv\""
    ),
  );
  for line in include_str!("../../../examples/factor-interactions/analysis.td")
    .lines()
    .skip(1)
    .take(4)
  {
    run(&mut session, line);
  }
  session
}

fn reference(model: &str, key: &str) -> Vec<f64> {
  let prefix = format!("{model},{key},");
  include_str!("../../../examples/factor-interactions/reference.csv")
    .lines()
    .find_map(|line| line.strip_prefix(&prefix))
    .unwrap()
    .split(',')
    .map(|s| s.parse().unwrap())
    .collect()
}

fn close(actual: f64, expected: f64) {
  assert!(
    (actual - expected).abs() < 2e-8,
    "{actual:.16} versus {expected:.16}"
  );
}

fn check_margins(session: &mut Session, model: &str) {
  let expected = reference(model, "effects");
  let mut effects = match run(session, "estat margins") {
    ExecutionResult::LogitMarginalEffects(m) => m.effects,
    ExecutionResult::ProbitMarginalEffects(m) => m.effects,
    _ => panic!(),
  };
  assert_eq!(
    [&effects[0].name, &effects[1].name].map(String::as_str),
    ["x", "treated"]
  );
  let ExecutionResult::BinaryDiscreteChange(change) =
    run(session, "estat margins, discrete(treated)")
  else {
    panic!()
  };
  effects.push(change.effect);
  for (name, base) in [("region", "West"), ("period", "0")] {
    let ExecutionResult::BinaryFactorContrasts(m) =
      run(session, &format!("estat margins, factor({name})"))
    else {
      panic!()
    };
    assert_eq!(m.baseline_level, base);
    assert_eq!(m.observation_count, 237);
    effects.extend(m.contrasts.into_iter().map(|c| c.effect));
  }
  assert_eq!(effects.len(), 6);
  for (index, effect) in effects.iter().enumerate() {
    close(effect.value, expected[index]);
    close(effect.standard_error, expected[6 + index]);
    close(
      effect.confidence_lower,
      expected[index] - 1.959963984540054 * expected[6 + index],
    );
    close(
      effect.confidence_upper,
      expected[index] + 1.959963984540054 * expected[6 + index],
    );
  }
}

#[test]
fn two_way_factor_fits_and_counterfactuals_match_independent_r() {
  for (model, options) in [
    ("regress", ""),
    ("logit", ", robust"),
    ("probit", ", cluster(cluster)"),
  ] {
    let mut session = load();
    let fit = run(&mut session, &format!("{model} y {DESIGN}{options}"));
    let (sample, parameters, covariance) = match fit {
      ExecutionResult::Regression(r) => {
        assert_eq!(r.least_squares.degrees_of_freedom(), 225);
        (
          r.least_squares.sample.unwrap(),
          r.coefficients
            .into_iter()
            .map(|c| (c.name, c.value, c.standard_error.unwrap()))
            .collect::<Vec<_>>(),
          r.least_squares.covariance.matrix,
        )
      }
      ExecutionResult::Logit(r) | ExecutionResult::Probit(r) => {
        assert!(r.robust);
        assert_eq!(
          r.cluster.map(|c| c.group_count),
          (model == "probit").then_some(24)
        );
        (
          r.sample.unwrap(),
          r.coefficients
            .into_iter()
            .map(|c| (c.name, c.value, c.standard_error))
            .collect(),
          r.covariance,
        )
      }
      _ => panic!(),
    };
    assert_eq!(
      sample.retained_indices,
      (0..240)
        .filter(|i| ![4, 11, 17].contains(i))
        .collect::<Vec<_>>()
    );
    assert_eq!(parameters.len(), NAMES.len());
    let beta = reference(model, "beta");
    for (i, (name, value, se)) in parameters.iter().enumerate() {
      assert_eq!(name, NAMES[i]);
      close(*value, beta[i]);
      let row = reference(model, &format!("cov{}", i + 1));
      close(*se, row[i].sqrt());
      assert_eq!(covariance[i].len(), row.len());
      for (a, b) in covariance[i].iter().zip(row) {
        close(*a, b);
      }
    }
    let retained = session.state().estimation;
    run(&mut session, "predict index, xb");
    if model != "regress" {
      run(&mut session, "predict prob, pr interval");
      run(&mut session, "predict prob_se, pr se");
    }
    let ExecutionResult::Head(head) = run(&mut session, "head 240") else {
      panic!()
    };
    for id in [1, 2, 3, 18, 119, 120, 121, 122, 123, 238, 239, 240] {
      let row = &head.rows[id - 1];
      let expected = reference(model, &format!("row{id}"));
      for (cell, column) in row[9..].iter().zip([0, 1, 3, 4, 2]) {
        let CellValue::Float(value) = cell else {
          panic!("{id} {cell:?}")
        };
        close(*value, expected[column]);
      }
    }
    for i in [4, 11] {
      assert!(head.rows[i][9..].iter().all(|c| c == &CellValue::Null));
    }
    run(&mut session, "replace region = 'New' if id == 1");
    run(&mut session, "replace x = x + 1 if id == 2");
    run(&mut session, "predict revised, xb");
    let ExecutionResult::Head(head) = run(&mut session, "head 2") else {
      panic!()
    };
    assert_eq!(head.rows[0].last(), Some(&CellValue::Null));
    let Some(CellValue::Float(revised)) = head.rows[1].last() else {
      panic!()
    };
    close(*revised, reference(model, "row2")[0] + beta[3] + beta[5]);
    if model != "regress" {
      run(&mut session, "replace treated = 1 - treated");
      run(&mut session, "replace period = 1 - period");
      check_margins(&mut session, model);
    }
    assert_eq!(session.state().estimation, retained);
  }
}

#[test]
fn explicit_terms_match_shorthand_and_bad_designs_clear_stale_fits() {
  let mut s = load();
  run(&mut s, "logit y c.x##ib(West).region");
  let state = s.state().estimation;
  run(&mut s, "logit y x ib(West).region c.x#i.region");
  assert_eq!(s.state().estimation, state);
  run(&mut s, "regress y c.x##c.treated");
  let state = s.state().estimation;
  run(&mut s, "regress y x treated c.x#c.treated");
  assert_eq!(s.state().estimation, state);
  for bad in [
    "logit y i.region#c.x",
    "logit y i.region##c.x c.x#i.region",
    "probit y i.region##i.region",
    "regress y ib(East).region ib(West).region##c.x",
    "regress y i.region##c.x, noconstant",
    "regress y i.region##i.period if id > 120",
    "regress y i.region##i.group_code",
    "logit y i.region##i.is_west",
    "regress y i.id##i.region",
  ] {
    run(&mut s, "regress y x");
    let before = s.state().active_dataset;
    assert!(s.execute(parse_command(bad).unwrap()).is_err(), "{bad}");
    assert_eq!(s.state().estimation, None, "{bad}");
    assert_eq!(s.state().active_dataset, before);
  }
}

#[test]
fn changing_only_one_encoding_of_a_mixed_role_source_is_rejected() {
  let mut session = load();
  run(&mut session, "logit y i.period##c.x c.treated#c.period");
  run(&mut session, "predict p, pr");
  let before = session.state();
  for command in [
    "estat margins",
    "estat margins, factor(period)",
    "estat margins, discrete(period)",
  ] {
    let error = session
      .execute(parse_command(command).unwrap())
      .unwrap_err();
    assert!(
      error
        .to_string()
        .contains("both a factor and a continuous input")
    );
    assert_eq!(session.state(), before);
  }
  run(&mut session, "estat margins, discrete(treated)");
  assert_eq!(session.state(), before);
}
