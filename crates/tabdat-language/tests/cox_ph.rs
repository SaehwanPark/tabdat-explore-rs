use tabdat_language::{Command, CoxTimeScale, EstatSubcommand, parse_command};
#[test]
fn proportional_hazards_diagnostics_select_one_time_function() {
  for (suffix, expected, want_detail) in [
    ("", CoxTimeScale::Identity, false),
    (", Detail", CoxTimeScale::Identity, true),
    (", LOG detail", CoxTimeScale::Log, true),
    (", detail rank", CoxTimeScale::Rank, true),
    (", km", CoxTimeScale::Km, false),
  ] {
    let c = parse_command(&format!("estat PHtest{suffix}")).unwrap();
    assert_eq!(
      c,
      serde_json::from_value::<Command>(serde_json::to_value(&c).unwrap()).unwrap()
    );
    let Command::Estat { command } = c else {
      panic!()
    };
    assert_eq!(
      command.subcommand,
      EstatSubcommand::PhTest {
        scale: expected,
        detail: want_detail
      }
    );
  }
  for bad in [
    "x",
    " , rank km",
    ", detail detail",
    ", log LOG",
    ", km(x)",
    ", detail(x)",
    ", time(x)",
    ", robust",
    ", foo",
  ] {
    assert!(
      parse_command(&format!("estat phtest {bad}")).is_err(),
      "{bad}"
    );
  }
}
