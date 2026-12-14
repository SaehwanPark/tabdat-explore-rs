use super::*;

pub(super) fn ratio_option(options: &[UseOption], has_predictor: bool) -> Result<bool, ParseError> {
  let mut selected = options
    .iter()
    .filter(|o| matches!(o.name.as_str(), "hr" | "nohr"));
  let Some(first) = selected.next() else {
    return Ok(false);
  };
  if first.value != UseOptionValue::Flag || selected.next().is_some() {
    return Err(ParseError::new("choose hr or nohr once without a value"));
  }
  let ratios = first.name == "hr";
  if ratios && !has_predictor {
    return Err(ParseError::new("hr requires at least one predictor"));
  }
  Ok(ratios)
}

pub(super) fn parse(body: &str) -> Result<Command, ParseError> {
  let (arguments, mut options) = match first_unquoted_comma(body) {
    Some(i) => (&body[..i], parse_use_options(&body[i + 1..])?),
    None => (body, Vec::new()),
  };
  let parts = parse_simple_body(arguments, false)?;
  if parts.has_condition
    || parts.has_options
    || parts.has_assignment
    || parts.missing_condition_expression
  {
    return Err(ParseError::new(
      "stcox expects syntax: stcox <time_var> [xvars], failure(<event>) [enter(start)] [strata(group)] [breslow | efron | exactp] [robust | cluster(group)] [kp]",
    ));
  }
  for option in &mut options {
    option.name.make_ascii_lowercase();
    if !matches!(
      option.name.as_str(),
      "breslow"
        | "efron"
        | "exactp"
        | "failure"
        | "robust"
        | "kp"
        | "enter"
        | "strata"
        | "cluster"
        | "hr"
        | "nohr"
    ) {
      return Err(ParseError::new(format!(
        "stcox unsupported option: {}",
        option.name
      )));
    }
    if option.name == "robust" && option.value != UseOptionValue::Flag {
      return Err(ParseError::new(
        "stcox option robust does not accept a value",
      ));
    }
    if option.name == "kp" && option.value != UseOptionValue::Flag {
      return Err(ParseError::new("stcox option kp does not accept a value"));
    }
  }
  if options.iter().filter(|o| o.name == "robust").count() > 1 {
    return Err(ParseError::new(
      "stcox option robust may only be supplied once",
    ));
  }
  let mut ties = options
    .iter()
    .filter(|o| matches!(o.name.as_str(), "breslow" | "efron" | "exactp"));
  let (efron, exactp) = match ties.next() {
    None => (false, false),
    Some(option) if option.value == UseOptionValue::Flag && ties.next().is_none() => {
      (option.name == "efron", option.name == "exactp")
    }
    _ => {
      return Err(ParseError::new(
        "stcox accepts breslow, efron or exactp once without a value",
      ));
    }
  };
  let explicit_time = options.iter().any(|o| o.name == "failure");
  let hazard_ratios = ratio_option(&options, parts.arguments.len() > usize::from(explicit_time))?;
  if options.iter().filter(|o| o.name == "kp").count() > 1 {
    return Err(ParseError::new("stcox option kp may only be supplied once"));
  }
  let variable = |name: &str| -> Result<Option<String>, ParseError> {
    let mut matching = options.iter().filter(|o| o.name == name);
    let Some(option) = matching.next() else {
      return Ok(None);
    };
    if let UseOptionValue::Identifiers(values) = &option.value
      && values.len() == 1
      && matching.next().is_none()
    {
      return Ok(Some(values[0].clone()));
    }
    Err(ParseError::new(format!(
      "stcox {name}() expects one variable and can appear once"
    )))
  };
  let entry_variable = variable("enter")?;
  let cluster_variable = variable("cluster")?;
  let strata_variable = variable("strata")?;
  let robust = options.iter().any(|o| o.name == "robust");
  if exactp && (robust || cluster_variable.is_some()) {
    return Err(ParseError::new(
      "stcox exactp requires model-based inference without robust or cluster()",
    ));
  }
  if cluster_variable.is_some() && robust {
    return Err(ParseError::new(
      "stcox accepts either robust or cluster(), not both",
    ));
  }
  if !explicit_time {
    if entry_variable.is_some() {
      return Err(ParseError::new(
        "use enter() in stset or specify time and failure() together",
      ));
    }
    return Ok(Command::DeclaredStcox {
      command: DeclaredStcoxCommand {
        efron,
        exactp,
        strata_variable,
        hazard_ratios,
        predictors: parts.arguments.into_iter().map(|a| a.text).collect(),
        robust,
        cluster_variable,
        kp: options.iter().any(|o| o.name == "kp"),
      },
    });
  }
  if parts.arguments.is_empty() {
    return Err(ParseError::new(
      "stcox requires an explicit exit time with failure()",
    ));
  }
  let failures: Vec<_> = options.iter().filter(|o| o.name == "failure").collect();
  if failures.len() != 1 {
    return Err(ParseError::new(
      "stcox requires exactly one failure(variable) option",
    ));
  }
  let UseOptionValue::Identifiers(names) = &failures[0].value else {
    return Err(ParseError::new("stcox option failure expects one variable"));
  };
  if names.len() != 1 {
    return Err(ParseError::new("stcox option failure expects one variable"));
  }
  if entry_variable.as_deref() == Some(parts.arguments[0].text.as_str()) {
    return Err(ParseError::new(
      "stcox entry and exit variables must be distinct",
    ));
  }
  Ok(Command::Stcox {
    command: StcoxCommand {
      efron,
      exactp,
      strata_variable,
      hazard_ratios,
      entry_variable,
      cluster_variable,
      time_variable: parts.arguments[0].text.clone(),
      predictors: parts.arguments[1..]
        .iter()
        .map(|a| a.text.clone())
        .collect(),
      failure_variable: names[0].clone(),
      robust,
      kp: options.iter().any(|o| o.name == "kp"),
    },
  })
}

pub(super) fn ph_test(body: &str) -> Result<Command, ParseError> {
  let options = first_unquoted_comma(body)
    .map(|i| parse_use_options(&body[i + 1..]))
    .transpose()?
    .unwrap_or_default();
  let mut detail = false;
  let mut scale = None;
  let invalid = || ParseError::new("estat phtest accepts detail and at most one of log, rank, km");
  for option in options {
    if option.value != UseOptionValue::Flag {
      return Err(invalid());
    }
    match option.name.to_ascii_lowercase().as_str() {
      "detail" if !detail => detail = true,
      "log" if scale.is_none() => scale = Some(CoxTimeScale::Log),
      "rank" if scale.is_none() => scale = Some(CoxTimeScale::Rank),
      "km" if scale.is_none() => scale = Some(CoxTimeScale::Km),
      _ => return Err(invalid()),
    }
  }
  Ok(Command::Estat {
    command: EstatCommand {
      subcommand: EstatSubcommand::PhTest {
        scale: scale.unwrap_or(CoxTimeScale::Identity),
        detail,
      },
    },
  })
}

#[cfg(test)]
mod tests {
  use super::*;
  #[test]
  fn parses_cox_breslow_baseline_and_explicit_design() {
    for text in [
      "stcox t, failure(d)",
      "STCOX `t` `x one` z, robust failure(`d`)",
    ] {
      let Command::Stcox { command } = parse_command(text).unwrap() else {
        panic!("stcox")
      };
      assert_eq!(command.time_variable, "t");
      assert_eq!(command.failure_variable, "d");
      assert!(!command.kp);
      if command.robust {
        assert_eq!(command.predictors, ["x one", "z"]);
      } else {
        assert!(command.predictors.is_empty());
      }
    }
  }

  #[test]
  fn parses_kalbfleisch_prentice_baseline_request() {
    let Command::Stcox { command } = parse_command("stcox t x, failure(d) kp").unwrap() else {
      panic!("stcox")
    };
    assert!(command.kp);
    assert_eq!(command.predictors, ["x"]);
  }
  #[test]
  fn rejects_unsupported_or_ambiguous_cox_requests() {
    for text in [
      "stcox, failure(d)",
      "stcox t, enter(s)",
      "stcox t, failure()",
      "stcox t, failure(d e)",
      "stcox t, failure(d) failure(e)",
      "stcox t, failure(d) robust robust",
      "stcox t, failure(d) robust=true",
      "stcox t, failure(d) kp=true",
      "stcox t, failure(d) kp kp",
      "stcox t, failure(d) noconstant",
      "stcox t, failure(d) cluster(id) robust",
      "stcox t, failure(d) enter(s) enter(u)",
      "stcox t, failure(d) enter(t)",
      "stcox t, failure(d) enter",
      "stcox t, failure(d) cluster(id) cluster(id)",
      "stcox t, failure(d) cluster(id person)",
      "stcox t, failure(d) enter(s x)",
      "stcox t, failure(d) ties(efron)",
      "stcox t x if x>0, failure(d)",
      "stcox t = x, failure(d)",
      "stcox t, failure(d) dist(weibull)",
    ] {
      assert!(parse_command(text).is_err(), "{text}");
    }
  }
}
