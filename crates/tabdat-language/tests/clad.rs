use tabdat_domain::{Capability, Command, CommandEffect, PredictKind};
use tabdat_language::parse_command;

#[test]
fn clad_requires_a_finite_lower_limit_and_exact_unsigned_seed() {
  let parsed = parse_command("clad y x, seed(18446744073709551615) ll(-2.5)").unwrap();
  assert_eq!(parsed.effects(), &[CommandEffect::Read]);
  assert_eq!(parsed.name(), "clad");
  assert!(
    parsed
      .requirements()
      .contains(&Capability::ClassicalStatistics)
  );
  assert!(parsed.requirements().contains(&Capability::Data));
  assert_eq!(
    serde_json::from_str::<Command>(&serde_json::to_string(&parsed).unwrap()).unwrap(),
    parsed
  );
  let Command::Clad { command: c } = parsed else {
    panic!()
  };
  assert_eq!((c.outcome.as_str(), c.predictor.as_str()), ("y", "x"));
  assert_eq!(
    (c.seed, c.replications, c.drop_boundary),
    (u64::MAX, 100, false)
  );
  assert_eq!(c.lower_limit, "-2.5");
  for b in [2, 500] {
    let Command::Clad { command } =
      parse_command(&format!("CLAD y x, ll(0) reps({b}) dropboundary seed(0)")).unwrap()
    else {
      panic!()
    };
    assert_eq!(command.replications, b);
    assert!(command.drop_boundary);
  }
  let Command::Predict { command } = parse_command("predict clipped, median").unwrap() else {
    panic!()
  };
  assert_eq!(command.kind, PredictKind::CensoredMedian);
}

#[test]
fn reject_ambiguous_specs_and_unsupported_inference_at_parse_time() {
  for cmd in [
    "clad y",
    "clad y x",
    "clad y x, ll(0)",
    "clad y x, seed(1)",
    "clad y y, ll(0) seed(1)",
    "clad y x z, ll(0) seed(1)",
    "clad y x if x>0, ll(0) seed(1)",
    "clad y x, ll(NaN) seed(1)",
    "clad y x, ll(0) seed(1.5)",
    "clad y x, ll(0) seed(-1)",
    "clad y x, ll(0) seed(18446744073709551616)",
    "predict wrong, median xb",
    "predict wrong, median mean",
    "predict wrong, median(1)",
    "predict wrong, median se",
    "predict wrong, median interval",
    "predict wrong, median median",
  ] {
    assert!(parse_command(cmd).is_err(), "{cmd}");
  }
  for extra in [
    "seed(5)",
    "ll(2)",
    "reps(1)",
    "reps(501)",
    "reps(2.5)",
    "reps(4) reps(4)",
    "dropboundary dropboundary",
    "dropboundary(1)",
    "noconstant",
    "robust",
    "cluster(id)",
    "ul(10)",
    "weight(w)",
  ] {
    let cmd = format!("clad y x, seed(4) ll(0) {extra}");
    assert!(parse_command(&cmd).is_err(), "{cmd}");
  }
}
