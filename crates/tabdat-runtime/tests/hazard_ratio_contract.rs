use tabdat_domain::ExecutionResult;
use tabdat_language::{Command, parse_command};
use tabdat_runtime::Session;

fn run(s: &mut Session, line: &str) -> ExecutionResult {
  s.execute(parse_command(line).unwrap_or_else(|e| panic!("{line} {e}")))
    .unwrap_or_else(|e| panic!("{line} {e}"))
}
fn sample() -> Session {
  let mut s = Session::new();
  let path = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/fixtures/duration_exponential/input.csv"
  );
  run(&mut s, &format!("use \"{path}\""));
  run(&mut s, "stset spell, failure(censor1)");
  s
}

#[test]
fn displayed_ratios_use_only_slopes_and_do_not_change_the_owned_fit_or_predictions() {
  for (base, suffix) in [
    ("streg reprate age,", "dist(exponential) robust"),
    (
      "streg spell reprate age,",
      "failure(censor1) dist(exponential) noconstant cluster(ui)",
    ),
    ("streg reprate age,", "dist(weibull)"),
    (
      "streg spell reprate age,",
      "failure(censor1) dist(weibull) frailty(invgauss)",
    ),
    ("streg reprate age,", "dist(gompertz) noconstant robust"),
    ("stcox spell reprate age,", "failure(censor1) kp robust"),
    ("stcox reprate age,", "cluster(ui)"),
  ] {
    let mut s = sample();
    let standard = run(&mut s, &format!("{base} nohr {suffix}"));
    let saved = s.state();
    let hr = run(&mut s, &format!("{base} hr {suffix}"));
    assert_eq!(saved, s.state());
    let ordinary = serde_json::to_value(&standard).unwrap();
    let mut report = serde_json::to_value(&hr).unwrap();
    let ratios = report["payload"]
      .as_object_mut()
      .unwrap()
      .remove("hazard_ratios")
      .unwrap();
    assert_eq!(ordinary, report);
    let coef = report["payload"]["coefficients"].as_array().unwrap();
    assert_eq!(ratios.as_array().unwrap().len(), 2);
    for i in 0..2 {
      let b = &coef[coef.len() - 2 + i];
      let r = &ratios[i];
      assert_eq!(r["name"], ["reprate", "age"][i]);
      assert_eq!(r["name"], b["name"]);
      let ratio = b["value"].as_f64().unwrap().exp();
      assert_eq!(r["value"], ratio);
      let se = ratio * b["standard_error"].as_f64().unwrap();
      assert!((se - r["standard_error"].as_f64().unwrap()).abs() <= 2e-14 * se);
      assert_eq!(r["statistic"], b["statistic"]);
      assert_eq!(r["p_value"], b["p_value"]);
      for f in ["confidence_lower", "confidence_upper"] {
        if let Some(x) = b[f].as_f64() {
          assert_eq!(r[f], x.exp());
        } else {
          assert!(r[f].is_null());
        }
      }
    }
    run(&mut s, "predict h, xb");
    assert_eq!(s.state().estimation, saved.estimation);
    run(&mut s, &format!("{base} {suffix}"));
    run(&mut s, "predict b, xb");
    run(
      &mut s,
      r#"sql """SELECT CASE WHEN count(*) FILTER (WHERE h IS DISTINCT FROM b)=0 THEN 1 ELSE error('index changed') END FROM active""""#,
    );
  }
}

#[test]
fn synthetic_empty_ratio_request_clears_stale_inference_without_mutating_source() {
  let mut s = sample();
  let signature = run(&mut s, "datasignature");
  for line in [
    "streg spell, failure(censor1) dist(exponential)",
    "stcox spell, failure(censor1)",
  ] {
    run(&mut s, "stcox reprate, hr");
    let mut c = parse_command(line).unwrap();
    match &mut c {
      Command::Streg { command } => command.hazard_ratios = true,
      Command::Stcox { command } => command.hazard_ratios = true,
      _ => panic!(),
    }
    let error = s.execute(c).unwrap_err();
    assert!(error.to_string().contains("predictor"));
    assert!(s.state().estimation.is_none());
    assert_eq!(signature, run(&mut s, "datasignature"));
  }
}
