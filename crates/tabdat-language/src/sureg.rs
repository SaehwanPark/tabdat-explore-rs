use super::*;

fn equations<'a>(
  mut ts: &'a [Token],
  syntax: &impl Fn() -> ParseError,
) -> Result<(Vec<SurEquation>, &'a [Token]), ParseError> {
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
  Ok((equations, ts))
}

pub(super) fn parse_reg3(body: &str) -> Result<Command, ParseError> {
  let syntax = || {
    ParseError::new(
      "reg3 expects (outcome predictors) (outcome predictors) [...] [, endog(variables) exog(instruments) ireg3]",
    )
  };
  let tokens = tokenize(body)?;
  let (equations, tail) = equations(&tokens, &syntax)?;
  let mut command = Reg3Spec {
    equations,
    endogenous: Vec::new(),
    exogenous: Vec::new(),
    ireg3: false,
  };
  if let [comma, mut_tail @ ..] = tail {
    if comma.kind != TokenKind::Symbol || comma.text != "," || mut_tail.is_empty() {
      return Err(syntax());
    }
    let mut tail = mut_tail;
    while let Some((option, rest)) = tail.split_first() {
      if !matches!(option.kind, TokenKind::Identifier { quoted: false }) {
        return Err(syntax());
      }
      tail = rest;
      let dest = match option.text.to_ascii_lowercase().as_str() {
        "ireg3" if !command.ireg3 => {
          command.ireg3 = true;
          continue;
        }
        "endog" if command.endogenous.is_empty() => &mut command.endogenous,
        "exog" if command.exogenous.is_empty() => &mut command.exogenous,
        _ => return Err(syntax()),
      };
      let Some((open, items)) = tail.split_first() else {
        return Err(syntax());
      };
      if open.kind != TokenKind::Symbol || open.text != "(" {
        return Err(syntax());
      }
      let end = items
        .iter()
        .position(|t| t.kind == TokenKind::Symbol && t.text == ")")
        .ok_or_else(syntax)?;
      if end == 0
        || items[..end]
          .iter()
          .any(|t| !matches!(t.kind, TokenKind::Identifier { .. }))
      {
        return Err(syntax());
      }
      dest.extend(items[..end].iter().map(|t| t.text.clone()));
      tail = &items[end + 1..];
    }
  }
  command
    .design(0)
    .map_err(|err| ParseError::new(format!("reg3: {err}")))?;
  Ok(Command::Reg3 { command })
}

pub(super) fn parse(body: &str) -> Result<Command, ParseError> {
  let syntax = || {
    ParseError::new("sureg expects (outcome predictors) (outcome predictors) [...] [, isure corr]")
  };
  let tokens = tokenize(body)?;
  let (equations, ts) = equations(&tokens, &syntax)?;
  let (mut corr, mut isure) = (false, false);
  if let [comma, options @ ..] = ts {
    if comma.kind != TokenKind::Symbol || comma.text != "," || options.is_empty() {
      return Err(syntax());
    }
    for token in options {
      if !matches!(token.kind, TokenKind::Identifier { quoted: false }) {
        return Err(syntax());
      }
      match token.text.to_ascii_lowercase().as_str() {
        "corr" if !corr => corr = true,
        "isure" if !isure => isure = true,
        _ => return Err(syntax()),
      }
    }
  }
  let command = SuregCommand {
    equations,
    corr,
    isure,
  };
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
