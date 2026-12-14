use super::*;

const USAGE: &str = "lpoly expects y x, bwidth(h) kernel(epan2) generate(name) [degree(0|1) at(grid) se(name) slope(name) slopese(name) neighbors(name)]";

fn identifier(token: &Token) -> Result<String, ParseError> {
  if !matches!(token.kind, TokenKind::Identifier { .. }) || token.text.is_empty() {
    return Err(ParseError::new(USAGE));
  }
  Ok(token.text.clone())
}

pub(super) fn parse(body: &str) -> Result<Command, ParseError> {
  let comma = first_unquoted_comma(body).ok_or_else(|| ParseError::new(USAGE))?;
  let terms = tokenize(&body[..comma])?;
  let [y, x] = terms.as_slice() else {
    return Err(ParseError::new(USAGE));
  };
  let outcome = identifier(y)?;
  let predictor = identifier(x)?;
  // kernel(epan2) denotes a kernel family here. The shared matching parser
  // gives kernel() a numeric bandwidth, so keep these option grammars local.
  let options = tokenize(&body[comma + 1..])?;
  let mut rest = options.as_slice();
  let (mut kernel, mut bandwidth, mut degree) = (false, None, None);
  let (mut target, mut at, mut se, mut slope, mut slope_se, mut neighbors) =
    (None, None, None, None, None, None);
  while !rest.is_empty() {
    let [name, open, tail @ ..] = rest else {
      return Err(ParseError::new(USAGE));
    };
    if !matches!(name.kind, TokenKind::Identifier { quoted: false })
      || open.kind != TokenKind::Symbol
      || open.text != "("
    {
      return Err(ParseError::new(USAGE));
    }
    let end = tail
      .iter()
      .position(|v| v.kind == TokenKind::Symbol && v.text == ")")
      .ok_or_else(|| ParseError::new(USAGE))?;
    let arg = &tail[..end];
    rest = &tail[end + 1..];
    let name = name.text.to_ascii_lowercase();
    if name == "bwidth"
      && bandwidth.is_none()
      && !arg.is_empty()
      && arg.windows(2).all(|w| w[0].end == w[1].start)
      && arg.iter().all(|v| {
        !matches!(
          v.kind,
          TokenKind::String | TokenKind::Identifier { quoted: true }
        )
      })
    {
      bandwidth = Some(arg.iter().map(|v| v.text.as_str()).collect::<String>());
      continue;
    }
    let [value] = arg else {
      return Err(ParseError::new(USAGE));
    };
    match name.as_str() {
      "kernel"
        if !kernel
          && matches!(value.kind, TokenKind::Identifier { quoted: false })
          && value.text.eq_ignore_ascii_case("epan2") =>
      {
        kernel = true
      }
      "degree"
        if degree.is_none()
          && value.kind == TokenKind::Number
          && matches!(value.text.as_str(), "0" | "1") =>
      {
        degree = Some(u8::from(value.text == "1"))
      }
      "gen" | "generate" if target.is_none() => target = Some(identifier(value)?),
      "at" if at.is_none() => at = Some(identifier(value)?),
      "se" if se.is_none() => se = Some(identifier(value)?),
      "slope" if slope.is_none() => slope = Some(identifier(value)?),
      "slopese" if slope_se.is_none() => slope_se = Some(identifier(value)?),
      "neighbors" if neighbors.is_none() => neighbors = Some(identifier(value)?),
      _ => return Err(ParseError::new(USAGE)),
    }
  }
  let command = LpolyCommand {
    outcome,
    predictor,
    at,
    degree: degree.unwrap_or(0),
    se,
    slope,
    slope_se,
    neighbors,
    bandwidth: bandwidth
      .filter(|_| kernel)
      .ok_or_else(|| ParseError::new(USAGE))?,
    target: target.ok_or_else(|| ParseError::new(USAGE))?,
  };
  command.checked_bandwidth().map_err(ParseError::new)?;
  Ok(Command::Lpoly { command })
}
