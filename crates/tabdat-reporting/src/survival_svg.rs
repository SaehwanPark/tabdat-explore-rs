//! One step representation drives the terminal preview and the exported SVG.
//! At each exit append the pre-jump value first, then the post-jump value.
use crate::scatter_svg::xml;
use std::fmt::Write;
use tabdat_domain::{StsCurve, StsGraphResult, StsRow};

pub const MAX_GROUPS: usize = 8;
const COLORS: [&str; MAX_GROUPS] = [
  "#006c70", "#b54b21", "#52459c", "#36732a", "#a32d68", "#956413", "#15559c", "#43525b",
];
const DASH: [&str; MAX_GROUPS] = [
  "none", "9 4", "4 3", "12 3 2 3", "3 3", "14 4", "7 3 2 3", "2 5",
];
const RIGHT: f64 = 966.;
const Y: f64 = 123.;
const H: f64 = 333.;
const COLS: usize = 61;
const ROWS: usize = 13;
pub fn dimensions(svg: bool, groups: usize) -> (u32, u32) {
  if svg {
    (1024, 578 + groups as u32 * 30)
  } else {
    (COLS as u32, ROWS as u32)
  }
}

fn label(v: &str, max: usize) -> Result<(), String> {
  if v.trim().is_empty() || v.chars().count() > max || v.chars().any(char::is_control) {
    return Err(format!(
      "plot labels must contain 1 to {max} printable characters"
    ));
  }
  xml(v).map(|_| ())
}
pub fn validate(r: &StsGraphResult) -> Result<(), String> {
  label(&r.title, 56)?;
  label(&r.xtitle, 48)?;
  label(&r.ytitle, 36)?;
  if !(1..=MAX_GROUPS).contains(&r.groups.len())
    || r.estimates.tables.len() != r.groups.len()
    || !(2..=6).contains(&r.times.len())
    || r.times[0] != 0.
    || r.times.iter().any(|x| !x.is_finite())
    || r.times.windows(2).any(|s| s[0] >= s[1])
    || (r.estimates.curve != StsCurve::CumulativeHazard && r.y_max != 1.)
    || !r.y_max.is_finite()
    || r.y_max <= 0.
    || r.times.last() != Some(&r.estimates.summary.latest_exit)
    || !r.estimates.level.is_finite()
    || r.estimates.level <= 0.
    || r.estimates.level >= 100.
  {
    return Err("invalid survival plot dimensions".into());
  }
  let mut labels = std::collections::BTreeSet::new();
  for (g, table) in r.groups.iter().zip(&r.estimates.tables) {
    label(&g.label, 36)?;
    if !labels.insert(&g.label)
      || g.at_risk.len() != r.times.len()
      || !g.origin.is_finite()
      || g.origin < 0.
      || table.rows.is_empty()
    {
      return Err("invalid survival plot group".into());
    }
    let mut prev = g.origin;
    for p in &table.rows {
      let a = p.estimate;
      if !p.time.is_finite()
        || p.time <= prev
        || p.time > r.estimates.summary.latest_exit
        || !a.value.is_finite()
        || a.value < 0.
        || a.value > r.y_max
        || r.confidence
          && match (a.lower, a.upper) {
            (Some(l), Some(u)) => {
              !l.is_finite()
                || !u.is_finite()
                || l < 0.
                || l > a.value
                || a.value > u
                || u > r.y_max
            }
            (None, None) => false,
            _ => true,
          }
      {
        return Err("invalid survival plot coordinates".into());
      }
      prev = p.time;
    }
  }
  Ok(())
}

#[derive(Clone, Copy)]
enum Line {
  Estimate,
  Lower,
  Upper,
}

fn vertices(r: &StsGraphResult, i: usize, line: Line) -> Vec<(f64, f64)> {
  let mut value = if r.estimates.curve == StsCurve::Survival {
    1.
  } else {
    0.
  };
  let mut v = vec![(r.groups[i].origin, value)];
  for StsRow { time, estimate, .. } in &r.estimates.tables[i].rows {
    v.push((*time, value));
    let Some(next) = (match line {
      Line::Estimate => Some(estimate.value),
      Line::Lower => estimate.lower,
      Line::Upper => estimate.upper,
    }) else {
      break;
    };
    value = next;
    v.push((*time, value));
  }
  v
}

fn tick(x: f64) -> String {
  if x == 0. {
    "0".into()
  } else if !(1e-3..1e5).contains(&x) {
    format!("{x:.3e}")
  } else {
    format!("{x:.5}")
      .trim_end_matches('0')
      .trim_end_matches('.')
      .into()
  }
}
fn method(r: &StsGraphResult) -> String {
  let mut detail = r.estimates.curve.label().to_string();
  if r.confidence {
    let kind = if r.estimates.curve == StsCurve::CumulativeHazard {
      "log"
    } else {
      "log-log"
    };
    write!(
      detail,
      "   /   {}% pointwise {kind} limits",
      r.estimates.level
    )
    .unwrap();
  }
  detail
}
// Leave room for wide text, source keys and the first count using conservative
// glyph widths. All lines, ticks and risk rows share the adjusted axis.
fn em(text: &str) -> f64 {
  text
    .chars()
    .map(|c| match c {
      'i' | 'l' | ' ' | '.' | ',' | '-' => 0.38,
      'a'..='z' if c != 'w' && c != 'm' => 0.64,
      '0'..='9' => 0.58,
      'A'..='Z' if c != 'W' && c != 'M' => 0.8,
      _ => 1.06,
    })
    .sum()
}

fn coords(r: &StsGraphResult, left: f64, v: &[(f64, f64)]) -> String {
  let mut points = String::new();
  for &(t, y) in v {
    let px = left + (RIGHT - left) * (t / r.estimates.summary.latest_exit);
    let py = Y + H * (1. - y / r.y_max);
    write!(points, "{px:.5},{py:.5} ").unwrap();
  }
  points.pop();
  points
}

pub fn render(r: &StsGraphResult) -> Result<String, String> {
  validate(r)?;
  let (width, height) = dimensions(true, r.groups.len());
  let s = &r.estimates.summary;
  let left = r
    .groups
    .iter()
    .map(|g| 106. + 13. * em(&g.label))
    .fold(201., f64::max)
    .ceil();
  let middle = (left + RIGHT) / 2.;
  let axis_numbers = left - 16.;
  let title_size = (915. / em(&r.title)).min(26.).floor();
  let y_size = (344. / em(&r.ytitle)).min(16.).floor();
  let x_size = ((RIGHT - left + 60.) / em(&r.xtitle)).min(16.).floor();
  let title = xml(&r.title)?;
  let xname = xml(&r.xtitle)?;
  let yname = xml(&r.ytitle)?;
  let detail = method(r);
  let mut out = format!(
    r##"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" viewBox="0 0 {width} {height}" role="img" aria-labelledby="title desc">
<title id="title">{title}</title>
<desc id="desc">{detail}. {} subjects and {} failures. Counts at time zero use entry at zero. Curves stop at each group's last observed exit.</desc>
<rect width="100%" height="100%" fill="#ffffff"/>
<g font-family="Arial, Helvetica, sans-serif" fill="#172f40">
<rect x="34" y="27" width="5" height="56" rx="2" fill="#067d78"/>
<text x="54" y="48" font-size="{title_size}" font-weight="bold">{title}</text>
<text x="54" y="78" font-size="15" fill="#486271">{detail}</text>
<text x="966" y="78" font-size="15" text-anchor="end">{} subjects   /   {} failures</text>
<text transform="translate(58 289.5) rotate(-90)" text-anchor="middle" font-size="{y_size}" font-weight="bold">{yname}</text>
<text x="{middle}" y="518" text-anchor="middle" font-size="{x_size}" font-weight="bold">{xname}</text>
<g font-size="14" fill="#395263">
"##,
    s.subject_count, s.failure_count, s.subject_count, s.failure_count
  );
  for j in 0..=4 {
    let y = Y + H * (1. - j as f64 / 4.);
    let v = tick(r.y_max * j as f64 / 4.);
    writeln!(out,r##"<path d="M{left} {y} H966" stroke="#dae4e8"/><text x="{axis_numbers}" y="{}" text-anchor="end">{v}</text>"##,y+5.).unwrap();
  }
  for &t in &r.times {
    let x = left + (RIGHT - left) * (t / s.latest_exit);
    writeln!(out,r##"<path d="M{x} 123 V456" stroke="#e9eff1"/><text x="{x}" y="481" text-anchor="middle">{}</text>"##,tick(t)).unwrap();
  }
  writeln!(
    out,
    r##"</g><path d="M{left} 123 V456 H966" fill="none" stroke="#859ba5" stroke-width="1.25"/>"##
  )
  .unwrap();
  if r.confidence {
    for (i, color) in COLORS.iter().take(r.groups.len()).enumerate() {
      let mut band = vertices(r, i, Line::Lower);
      band.extend(vertices(r, i, Line::Upper).into_iter().rev());
      writeln!(out,r#"<polygon class="confidence" data-index="{i}" points="{}" fill="{color}" fill-opacity="0.12"/>"#,coords(r,left,&band)).unwrap();
      for (line, kind) in [(Line::Lower, "lower"), (Line::Upper, "upper")] {
        writeln!(out,r#"<polyline class="{kind}" data-index="{i}" points="{}" fill="none" stroke="{color}" stroke-opacity="0.58" stroke-dasharray="4 3" stroke-width="1.35"/>"#,coords(r,left,&vertices(r,i,line))).unwrap();
      }
    }
  }
  for (i, g) in r.groups.iter().enumerate() {
    writeln!(out,r#"<polyline class="estimate" data-index="{i}" points="{}" stroke="{}" stroke-width="2.8" stroke-linejoin="round" stroke-dasharray="{}" fill="none"><title>{}</title></polyline>"#,coords(r,left,&vertices(r,i,Line::Estimate)),COLORS[i],DASH[i],xml(&g.label)?).unwrap();
  }
  writeln!(out,r##"<rect x="27" y="537" width="970" height="{}" rx="8" fill="#f2f6f7"/>
<text x="42" y="560" font-size="14" font-weight="bold">At risk</text>
<text x="966" y="560" font-size="13" fill="#526a76" text-anchor="end">First count at 0+   /   Later counts just before each time</text>"##,height-550).unwrap();
  for (i, g) in r.groups.iter().enumerate() {
    let y = 585 + i * 30;
    let color = COLORS[i];
    writeln!(out,r#"<path d="M42 {} h25" stroke="{color}" stroke-width="3" stroke-dasharray="{}"/><text x="74" y="{y}" font-size="13" fill="{color}" font-weight="bold">{}</text>"#,y-4,DASH[i],xml(&g.label)?).unwrap();
    for (n, t) in g.at_risk.iter().zip(&r.times) {
      let x = left + (RIGHT - left) * (*t / s.latest_exit);
      writeln!(out,r#"<text class="risk" data-index="{i}" x="{x}" y="{y}" text-anchor="middle" font-size="14">{n}</text>"#).unwrap();
    }
  }
  out.push_str("</g></svg>\n");
  Ok(out)
}

// For one or two curves, keep adjoining horizontal and vertical edges so a
// rounded jump remains a step. Larger overlays use the group number instead.
#[derive(Default, Clone, Copy)]
struct Cell {
  groups: u8,
  links: u8,
  limit: bool,
}

impl Cell {
  fn symbol(self, numbered: bool) -> char {
    if self.groups == 0 {
      return if self.limit { '·' } else { ' ' };
    }
    if self.groups.count_ones() > 1 {
      return '+';
    }
    let index = self.groups.trailing_zeros();
    if numbered {
      return (b'1' + index as u8) as char;
    }
    let pair = match self.links {
      6 => ('┌', '┏'),
      12 => ('┐', '┓'),
      3 => ('└', '┗'),
      9 => ('┘', '┛'),
      1 | 4 | 5 => ('│', '┃'),
      _ => ('─', '━'),
    };
    if index == 0 { pair.0 } else { pair.1 }
  }
}

// Directions in links, clockwise from north, are 1, 2, 4, 8.
fn draw(grid: &mut [[Cell; COLS]; ROWS], r: &StsGraphResult, i: usize, line: Line) {
  let x = |t: f64| ((t / r.estimates.summary.latest_exit) * (COLS - 1) as f64).round() as usize;
  let y = |v: f64| ((1. - v / r.y_max) * (ROWS - 1) as f64).round() as usize;
  for pair in vertices(r, i, line).windows(2) {
    let [(a, b), (c, d)] = [pair[0], pair[1]];
    let (lo, hi) = (y(b).min(y(d)), y(b).max(y(d)));
    let (start, end) = (x(a), x(c));
    for (j, row) in grid[lo..=hi].iter_mut().enumerate() {
      for (k, cell) in row[start..=end].iter_mut().enumerate() {
        if matches!(line, Line::Estimate) {
          cell.groups |= 1 << i;
          cell.links |= u8::from(j > 0)
            + 2 * u8::from(start + k < end)
            + 4 * u8::from(lo + j < hi)
            + 8 * u8::from(k > 0);
        } else {
          cell.limit = true;
        }
      }
    }
  }
}

pub(super) fn terminal(r: &StsGraphResult) -> String {
  if let Err(e) = validate(r) {
    return format!("Invalid graph ({e})\n");
  }
  let mut grid = [[Cell::default(); COLS]; ROWS];
  let numbered = r.groups.len() > 2;
  for i in 0..r.groups.len() {
    if r.confidence {
      draw(&mut grid, r, i, Line::Lower);
      draw(&mut grid, r, i, Line::Upper);
    }
    draw(&mut grid, r, i, Line::Estimate);
  }
  let mut out = format!("{}\n{}\n{}\n", r.title, method(r), r.ytitle);
  for (j, row) in grid.iter().enumerate() {
    let label = if j % 3 == 0 {
      tick(r.y_max * (1. - j as f64 / (ROWS - 1) as f64))
    } else {
      String::new()
    };
    let content = row.iter().map(|p| p.symbol(numbered)).collect::<String>();
    writeln!(out, "{label:>11} │{}", content.trim_end()).unwrap();
  }
  writeln!(out, "            └{}", "─".repeat(COLS)).unwrap();
  let dx = (COLS - 1) / (r.times.len() - 1);
  let mut ruler = vec![' '; COLS + 6];
  for (j, &t) in r.times.iter().enumerate() {
    let text = tick(t);
    let start = (j * dx).saturating_sub(text.len() / 2);
    for (k, c) in text.chars().enumerate() {
      ruler[start + k] = c;
    }
  }
  writeln!(
    out,
    "             {}\n             {}",
    ruler.iter().collect::<String>().trim_end(),
    r.xtitle
  )
  .unwrap();
  if r.groups.len() > 1 {
    out.push_str("+ marks overlaps");
    if r.confidence {
      out.push_str("   ");
    }
  }
  if r.confidence {
    out.push_str("· marks pointwise limits");
  }
  if r.groups.len() > 1 || r.confidence {
    out.push('\n');
  }
  writeln!(out, "At risk at 0+ and just before each later time").unwrap();
  let width = r
    .times
    .iter()
    .map(|t| tick(*t).len())
    .chain(
      r.groups
        .iter()
        .flat_map(|g| &g.at_risk)
        .map(|v| v.to_string().len()),
    )
    .max()
    .unwrap()
    .max(6)
    + 1;
  let names = r
    .groups
    .iter()
    .map(|g| g.label.chars().count())
    .max()
    .unwrap()
    .max(4);
  write!(out, "    {:<names$}", "Time").unwrap();
  for &t in &r.times {
    write!(out, "{:>width$}", tick(t)).unwrap();
  }
  out.push('\n');
  for (i, g) in r.groups.iter().enumerate() {
    let key = if numbered {
      format!("[{}]", i + 1)
    } else if i == 0 {
      "───".into()
    } else {
      "━━━".into()
    };
    write!(out, "{key} {:<names$}", g.label).unwrap();
    for n in &g.at_risk {
      write!(out, "{n:>width$}").unwrap();
    }
    out.push('\n');
  }
  if let Some(path) = &r.path {
    writeln!(
      out,
      "Saved SVG {}",
      path.display().to_string().escape_debug()
    )
    .unwrap();
  }
  out
}
