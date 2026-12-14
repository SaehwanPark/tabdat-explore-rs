use super::*;

const SET: &str =
  "svyset expects psu [pweight=weight] [, strata(group)], no arguments, or svyset, clear";
const PREFIX: &str = "svy expects svy [, subpop(indicator)]: mean|total variable [variables] or regress|logit|logistic|probit|poisson outcome predictor [predictors]";

fn name(text: &str, syntax: &str) -> Result<String, ParseError> {
  let ts = tokenize(text)?;
  let [t] = ts.as_slice() else {
    return Err(ParseError::new(syntax));
  };
  if !matches!(t.kind, TokenKind::Identifier { .. }) || t.text.is_empty() {
    return Err(ParseError::new(syntax));
  }
  Ok(t.text.clone())
}

fn option(text: &str, key: &str, syntax: &str) -> Result<String, ParseError> {
  let ts = tokenize(text)?;
  let [k, open, v, close] = ts.as_slice() else {
    return Err(ParseError::new(syntax));
  };
  if !matches!(k.kind, TokenKind::Identifier { quoted: false })
    || !k.text.eq_ignore_ascii_case(key)
    || open.kind != TokenKind::Symbol
    || open.text != "("
    || close.kind != TokenKind::Symbol
    || close.text != ")"
    || !matches!(v.kind, TokenKind::Identifier { .. })
    || v.text.is_empty()
  {
    return Err(ParseError::new(syntax));
  }
  Ok(v.text.clone())
}

pub(super) fn parse_svyset(body: &str) -> Result<Command, ParseError> {
  let body = body.trim();
  let command = if body.is_empty() {
    SvysetCommand::Show
  } else if body
    .strip_prefix(',')
    .is_some_and(|v| v.trim().eq_ignore_ascii_case("clear"))
  {
    SvysetCommand::Clear
  } else {
    // Keep the bracket syntax local so the Python-compatible tokenizer
    // continues to reject brackets in all existing command contexts.
    let start = first_unquoted_delimiter(body, b'[').ok_or_else(|| ParseError::new(SET))?;
    let psu = name(&body[..start], SET)?;
    let rest = &body[start + 1..];
    let end = first_unquoted_delimiter(rest, b']').ok_or_else(|| ParseError::new(SET))?;
    let inner = tokenize(&rest[..end])?;
    let [key, equal, value] = inner.as_slice() else {
      return Err(ParseError::new(SET));
    };
    if !matches!(key.kind, TokenKind::Identifier { quoted: false })
      || !key.text.eq_ignore_ascii_case("pweight")
      || equal.kind != TokenKind::Symbol
      || equal.text != "="
      || !matches!(value.kind, TokenKind::Identifier { .. })
    {
      return Err(ParseError::new(SET));
    }
    let after = rest[end + 1..].trim();
    let strata = if after.is_empty() {
      None
    } else {
      Some(option(
        after
          .strip_prefix(',')
          .ok_or_else(|| ParseError::new(SET))?,
        "strata",
        SET,
      )?)
    };
    let design = SurveySpecification {
      psu,
      weight: value.text.clone(),
      strata,
    };
    if !design.valid() {
      return Err(ParseError::new(
        "survey roles require distinct nonempty identifiers",
      ));
    }
    SvysetCommand::Set { design }
  };
  Ok(Command::Svyset { command })
}

pub(super) fn parse_svy(body: &str) -> Result<Command, ParseError> {
  let colon = first_unquoted_colon(body).ok_or_else(|| ParseError::new(PREFIX))?;
  let before = body[..colon].trim();
  let subpopulation = if before.is_empty() {
    None
  } else {
    Some(option(
      before
        .strip_prefix(',')
        .ok_or_else(|| ParseError::new(PREFIX))?,
      "subpop",
      PREFIX,
    )?)
  };
  let ts = tokenize(&body[colon + 1..])?;
  let [stat, terms @ ..] = ts.as_slice() else {
    return Err(ParseError::new(PREFIX));
  };
  if !matches!(stat.kind, TokenKind::Identifier { quoted: false })
    || !(1..=MAX_SURVEY_COLUMNS).contains(&terms.len())
  {
    return Err(ParseError::new(PREFIX));
  }
  let mut variables: Vec<String> = Vec::new();
  for item in terms {
    if !matches!(item.kind, TokenKind::Identifier { .. })
      || item.text.is_empty()
      || variables.iter().any(|v| v.eq_ignore_ascii_case(&item.text))
    {
      return Err(ParseError::new(PREFIX));
    }
    variables.push(item.text.clone());
  }
  let statistic = match stat.text.to_ascii_lowercase().as_str() {
    "mean" => SurveyStatistic::Mean,
    "total" => SurveyStatistic::Total,
    estimator if variables.len() > 1 => {
      let command = SvyRegressCommand {
        outcome: variables.remove(0),
        predictors: variables,
        subpopulation,
      };
      let model = match estimator {
        "regress" => return Ok(Command::SvyRegress { command }),
        "logit" => SurveyGlm::Logit,
        "logistic" => SurveyGlm::Logistic,
        "probit" => SurveyGlm::Probit,
        "poisson" => SurveyGlm::Poisson,
        _ => return Err(ParseError::new(PREFIX)),
      };
      if terms.iter().any(|t| {
        matches!(t.kind, TokenKind::Identifier { quoted: false })
          && (t.text.eq_ignore_ascii_case("if") || t.text.eq_ignore_ascii_case("in"))
      }) {
        return Err(ParseError::new(
          "use svy, subpop(indicator): for domains or quote a column named if or in",
        ));
      }
      return Ok(Command::SvyGlm { command, model });
    }
    _ => return Err(ParseError::new(PREFIX)),
  };
  Ok(Command::Svy {
    command: SvyCommand {
      statistic,
      variables,
      subpopulation,
    },
  })
}
