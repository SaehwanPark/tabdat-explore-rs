use super::*;

pub(super) fn parse(body: &str) -> Result<Command, ParseError> {
  let syntax =
    || ParseError::new("sureg expects (outcome predictors) (outcome predictors) [...] [, corr]");
  let tokens = tokenize(body)?;
  let mut ts = tokens.as_slice();
  let mut equations = Vec::new();
  while ts
    .first()
    .is_some_and(|t| t.kind == TokenKind::Symbol && t.text == "(")
  {
    let end = ts
      .iter()
      .position(|t| t.kind == TokenKind::Symbol && t.text == ")")
      .ok_or_else(syntax)?;
    let [outcome, predictors @ ..] = &ts[1..end] else {
      return Err(syntax());
    };
    if predictors.is_empty()
      || !ts[1..end]
        .iter()
        .all(|t| matches!(t.kind, TokenKind::Identifier { .. }))
    {
      return Err(syntax());
    }
    equations.push(SurEquation {
      outcome: outcome.text.clone(),
      predictors: predictors.iter().map(|t| t.text.clone()).collect(),
    });
    ts = &ts[end + 1..];
  }
  let corr = match ts {
    [] => false,
    [comma, option]
      if comma.kind == TokenKind::Symbol
        && comma.text == ","
        && matches!(option.kind, TokenKind::Identifier { quoted: false })
        && option.text.eq_ignore_ascii_case("corr") =>
    {
      true
    }
    _ => return Err(syntax()),
  };
  let command = SuregCommand { equations, corr };
  command.validate(0).map_err(ParseError::new)?;
  Ok(Command::Sureg { command })
}

pub(super) fn prediction(
  target: String,
  mut options: Vec<UseOption>,
) -> Result<Command, ParseError> {
  let eq = parse_identifier_option("predict", &options, "equation")?
    .ok_or_else(|| ParseError::new("missing equation"))?;
  let [equation] = eq.as_slice() else {
    return Err(ParseError::new(
      "predict equation() requires one outcome name",
    ));
  };
  options.retain(|o| o.name != "equation");
  let Command::Predict { command } = parse_predict_options(target, options)? else {
    return Err(ParseError::new("invalid equation prediction"));
  };
  if equation.is_empty()
    || !matches!(
      command.kind,
      PredictKind::Xb
        | PredictKind::LinearIndexStandardError
        | PredictKind::Residuals
        | PredictKind::PosteriorPredictive
    )
  {
    return Err(ParseError::new(
      "equation() supports xb, stdp, xb se, xb interval, residuals or posterior_predictive",
    ));
  }
  Ok(Command::PredictEquation {
    command,
    equation: equation.clone(),
  })
}
