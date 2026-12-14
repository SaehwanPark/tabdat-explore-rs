use tabdat_language::{Command, CommandEffect, parse_command};

#[test]
fn parse_local_grid_with_ordered_targets_and_preserve_spelling() {
  let line = "LPOLY `log wage` X, DEGREE(1) slopese(dSE) gen(Yhat) at(Location) BWIDTH(2.5E-1) neighbors(nObs) KERNEL(EPAN2) slope(d) se(s)";
  let c = parse_command(line).unwrap();
  assert_eq!(c.name(), "lpoly");
  assert_eq!(c.effects(), &[CommandEffect::Read, CommandEffect::Write]);
  let Command::Lpoly { command } = &c else {
    panic!()
  };
  assert_eq!(command.outcome, "log wage");
  assert_eq!(command.predictor, "X");
  assert_eq!(command.at.as_deref(), Some("Location"));
  assert_eq!(command.bandwidth, "2.5E-1");
  assert_eq!(command.checked_bandwidth().unwrap(), 0.25);
  assert_eq!(command.degree, 1);
  assert_eq!(command.targets(), ["Yhat", "s", "d", "dSE", "nObs"]);
  let v = serde_json::to_value(&c).unwrap();
  assert_eq!(v["kind"], "lpoly");
  assert_eq!(serde_json::from_value::<Command>(v).unwrap(), c);
  let Command::Lpoly { command } =
    parse_command("lpoly y x, bwidth(3) kernel(epan2) generate(z)").unwrap()
  else {
    panic!()
  };
  assert_eq!(command.degree, 0);
  assert!(command.at.is_none());
  assert_eq!(command.targets(), ["z"]);
}

#[test]
fn reject_ambiguous_kernel_bandwidth_and_role_specifications() {
  for line in [
    "lpoly",
    "lpoly y x",
    "lpoly y x, gen(z) kernel(epan2)",
    "lpoly y x, gen(z) bwidth(3)",
    "lpoly y, gen(z) kernel(epan2) bwidth(3)",
    "lpoly y x g, gen(z) kernel(epan2) bwidth(3)",
    "lpoly y x, gen(z) kernel(epanechnikov) bwidth(3)",
    "lpoly y x, gen(z) kernel(epan2) bwidth(0)",
    "lpoly y x, gen(z) kernel(epan2) bwidth(-1)",
    "lpoly y x, gen(z) kernel(epan2) bwidth(1e999)",
    "lpoly y x, gen(z) kernel(epan2) bwidth(1 2)",
    "lpoly y x, gen(z) kernel(epan2) bwidth('1')",
    "lpoly y x, gen(z) kernel(epan2) bwidth(1",
    "lpoly y x, gen(z) kernel(epan2) bwidth(1))",
    "lpoly y x, kernel(epan2) bwidth(3)",
  ] {
    assert!(parse_command(line).is_err(), "{line}");
  }
  for extra in [
    "gen(q)",
    "generate(w)",
    "se(Z)",
    "degree(2)",
    "degree(+1)",
    "degree(1) degree(1)",
    "at(x) at(y)",
    "at(x y)",
    "neighbors(n) se(N)",
    "slope(x)",
    "slopese(y) degree(1)",
    "bwidth(2)",
    "kernel(epan2)",
    "robust",
    "ci",
    "nograph",
    "if x>0",
  ] {
    let line = format!("lpoly y x, gen(z) bwidth(1) kernel(epan2) {extra}");
    assert!(parse_command(&line).is_err(), "{line}");
  }
}
