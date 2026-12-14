use tabdat_domain::{CellValue, EstimationFamily, ExecutionResult};
use tabdat_language::parse_command;
use tabdat_runtime::Session;

fn run(s: &mut Session, text: &str) -> ExecutionResult {
  s.execute(parse_command(text).unwrap())
    .unwrap_or_else(|e| panic!("{text}: {e}"))
}
fn rejected(s: &mut Session, text: &str) -> String {
  s.execute(parse_command(text).unwrap())
    .unwrap_err()
    .to_string()
}
const FIT: &str = "clad y x, ll(-2) seed(10101) reps(4) dropboundary";

fn session() -> Session {
  let mut s = Session::new();
  run(
    &mut s,
    concat!(
      "use \"",
      env!("CARGO_MANIFEST_DIR"),
      "/../../examples/mma16p1tobit/mma16_seed.csv\""
    ),
  );
  run(
    &mut s,
    "sql WITH design AS (SELECT i,(i-28)/13.0+cos(i*0.7)/50 AS x FROM range(64) t(i))
    SELECT i,x,greatest(-2.0,-1.35+1.8*x+sin(i*3.9)+0.21*cos(i*2.1)) AS y FROM design
    UNION ALL SELECT -1,0,NULL UNION ALL SELECT 64,NULL,3 ORDER BY i into raw",
  );
  run(&mut s, "label variable x \"relative wage\"");
  s
}

#[test]
fn retained_line_scores_new_rows_without_outcomes_and_preserves_failed_predictions() {
  let mut s = session();
  let input = s.state();
  let ExecutionResult::Clad(result) = run(&mut s, FIT) else {
    panic!()
  };
  let sample = result.sample.as_ref().unwrap();
  assert_eq!(sample.total_observations, 66);
  assert_eq!(sample.dropped_observations, 2);
  assert_eq!(sample.retained_indices, (1..=64).collect::<Vec<_>>());
  assert_eq!(result.final_observation_count, 39);
  assert_eq!(s.state().active_dataset, input.active_dataset);
  assert_eq!(s.state().named_tables, input.named_tables);
  let state = s.state().estimation.unwrap();
  assert_eq!(state.family(), EstimationFamily::Clad);
  run(
    &mut s,
    "sql SELECT * FROM (VALUES (1,-10.0::DOUBLE),(2,0.5),(3,NULL),(4,'inf'::DOUBLE)) t(i,x) ORDER BY i into newx",
  );
  run(&mut s, "predict index_value");
  run(&mut s, "predict clipped, median");
  let ExecutionResult::Table(t) = run(
    &mut s,
    "sql SELECT index_value,clipped FROM active ORDER BY i",
  ) else {
    panic!()
  };
  let eval = |x: f64| CellValue::Float(result.fitted.slope.mul_add(x, result.fitted.intercept));
  assert_eq!(t.rows[0], [eval(-10.), CellValue::Float(-2.)]);
  assert_eq!(t.rows[1], [eval(0.5), eval(0.5)]);
  for row in &t.rows[2..] {
    assert_eq!(row, &[CellValue::Null, CellValue::Null]);
  }
  for bad in [
    "predict clipped, median",
    "predict bad, residuals",
    "predict bad, mean",
    "predict bad, pr interval",
  ] {
    let before = s.state();
    rejected(&mut s, bad);
    assert_eq!(s.state(), before);
  }
  for (expr, reason) in [
    ("SELECT 1 AS z", "x"),
    ("SELECT 'bad' AS x", "numeric"),
    ("SELECT 1e308::DOUBLE AS x", "nonfinite"),
  ] {
    run(&mut s, &format!("sql {expr} into other"));
    let before = s.state();
    let e = rejected(&mut s, "predict failed, median");
    assert!(e.contains(reason), "{e}");
    assert_eq!(s.state(), before);
  }
  assert_eq!(s.state().estimation, Some(state));
}

#[test]
fn failed_new_fit_clears_stale_inference_but_preserves_data_and_stored_models() {
  let mut s = session();
  run(&mut s, "regress y x");
  run(&mut s, "estimates store previous");
  for (command, reason) in [
    ("clad y x, ll(-1) seed(1)", "lower limit"),
    ("clad y `i.x`, ll(-2) seed(1)", "numeric predictor"),
    ("clad y missing, ll(0) seed(1)", "missing"),
  ] {
    run(&mut s, FIT);
    let mut before = s.state();
    before.estimation = None;
    let e = rejected(&mut s, command);
    assert!(e.contains(reason), "{e}");
    assert_eq!(s.state(), before);
    assert!(rejected(&mut s, "predict m, median").contains("requires"));
  }
  run(
    &mut s,
    "sql SELECT i::DOUBLE AS x, (3+2*i)::DOUBLE AS y FROM range(3) t(i) into tiny",
  );
  run(&mut s, "regress y x");
  let mut before = s.state();
  before.estimation = None;
  let e = rejected(&mut s, "clad y x, ll(0) seed(1) reps(100)");
  assert!(e.contains("bootstrap replicate"), "{e}");
  assert_eq!(s.state(), before);
}
