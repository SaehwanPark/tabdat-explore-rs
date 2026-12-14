//! Frequency charts from native, ordered DuckDB groups.
use crate::scatter_svg::{label, xml};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;
use tabdat_domain::BarCategory;

pub const MAX_CATEGORIES: usize = 60;
const BAR: u32 = 472;
const ROW: u32 = 45;

pub struct RenderedBarSvg {
  pub svg: String,
  pub width: u32,
  pub height: u32,
  pub plotted_rows: u64,
  pub categories: Vec<BarCategory>,
}

fn categories(rows: Vec<(Option<String>, u64)>) -> Result<Vec<BarCategory>, String> {
  if rows.is_empty() || rows.len() > MAX_CATEGORIES {
    return Err(format!("requires 1 to {MAX_CATEGORIES} plotted categories"));
  }
  let mut frequencies = BTreeMap::new();
  let mut prepared = Vec::with_capacity(rows.len());
  for (value, count) in rows {
    if count == 0 {
      return Err("empty category".into());
    }
    let base = match value.as_deref() {
      None => "<missing>".to_owned(),
      Some(v) => {
        if v.chars().count() > 80 {
          return Err("category exceeds 80 characters".into());
        }
        xml(v)?;
        if v.is_empty() || v.trim() != v || v.chars().any(char::is_control) {
          format!("{v:?}")
        } else {
          v.to_owned()
        }
      }
    };
    *frequencies.entry(base.clone()).or_insert(0_usize) += 1;
    prepared.push((value, count, base));
  }
  // Reserve every literal, including labels that already look disambiguated.
  let mut used = BTreeSet::new();
  let mut result = Vec::with_capacity(prepared.len());
  for (value, count, base) in prepared {
    let mut label = base.clone();
    if frequencies[&base] > 1 {
      let tag = match value.as_deref() {
        None => "None",
        Some("<missing>") => "str='<missing>'",
        Some(_) => "value",
      };
      label = format!("{base} [{tag}]");
      let mut suffix = 2;
      while frequencies.contains_key(&label) || used.contains(&label) {
        label = format!("{base} [{tag}; {suffix}]");
        suffix += 1;
      }
    }
    if label.chars().count() > 104 {
      return Err("display label exceeds 104 characters".into());
    }
    used.insert(label.clone());
    result.push(BarCategory {
      value,
      label,
      count,
    });
  }
  Ok(result)
}

pub fn render_bar_svg(
  variable_label: &str,
  candidate_rows: u64,
  rows: Vec<(Option<String>, u64)>,
) -> Result<RenderedBarSvg, String> {
  let title = label(variable_label)?;
  let categories = categories(rows)?;
  let total = categories
    .iter()
    .try_fold(0_u64, |sum, c| sum.checked_add(c.count))
    .filter(|&n| n <= candidate_rows)
    .ok_or("inconsistent category counts")?;
  let omitted = candidate_rows - total;
  let max = categories.iter().map(|c| c.count).max().unwrap();
  let longest = categories
    .iter()
    .map(|c| c.label.chars().count())
    .max()
    .unwrap() as u32;
  let left = (48 + longest * 16).max(222);
  let bar_end = left + BAR;
  let count_x = bar_end + 182;
  let width = (count_x + 132).max(80 + 16 * variable_label.chars().count() as u32);
  let right = width - 38;
  let height = 170 + ROW * categories.len() as u32;
  let end = height - 26;
  let n = categories.len();
  let mut svg = format!(
    r##"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" viewBox="0 0 {width} {height}" role="img" aria-labelledby="title description" data-plotted="{total}" data-omitted="{omitted}" data-max="{max}" data-bar-width="{BAR}">
  <title id="title">Category counts for {title}</title>
  <desc id="description">{n} categories, {total} plotted observations and {omitted} omitted. Shares use plotted observations.</desc>
  <style>text{{font-family:Helvetica,Arial,sans-serif;fill:#163649;font-size:15px;font-variant-numeric:tabular-nums}}.muted{{fill:#526c7c;font-size:14px}}.head{{font-size:13px;font-weight:600;fill:#456074}}.count{{font-weight:600}}</style>
  <rect width="{width}" height="{height}" fill="white"/>
  <rect width="{width}" height="5" fill="#087c80"/>
  <text x="38" y="47" style="font-size:24px;font-weight:700">Category counts</text>
  <text x="38" y="74" class="muted">{title}</text>
  <text x="{right}" y="44" text-anchor="end" class="muted">{n} categories &#183; {total} plotted &#183; {omitted} omitted</text>
  <text x="38" y="119" class="head">Category</text>
  <text x="{left}" y="119" class="head">0%</text>
  <text x="{bar_end}" y="119" text-anchor="end" class="head">100%</text>
  <text x="{count_x}" y="119" text-anchor="end" class="head">Count</text>
  <text x="{right}" y="119" text-anchor="end" class="head">Share</text>
  <path d="M38 133H{right}M38 {end}H{right}" stroke="#b9cdd6"/>
"##
  );
  for (i, c) in categories.iter().enumerate() {
    let y = 144 + ROW * i as u32;
    let base = y + 17;
    let label = xml(&c.label)?;
    let count = c.count;
    let missing = c.value.is_none();
    let fill = if missing { "#bd581f" } else { "#087c80" };
    let span = f64::from(BAR) * count as f64 / total as f64;
    let share = 100. * (count as f64 / total as f64);
    writeln!(
      svg,
      r##"  <g class="category" data-label="{label}" data-missing="{missing}" data-count="{count}">
    <title>{label} &#183; {count} of {total}</title>
    <text x="38" y="{base}" xml:space="preserve">{label}</text>
    <rect x="{left}" y="{y}" width="{BAR}" height="24" rx="2" fill="#edf3f5"/>
    <rect class="bar" x="{left}" y="{y}" width="{span}" height="24" fill="{fill}"/>
    <text x="{count_x}" y="{base}" text-anchor="end" class="count">{count}</text>
    <text x="{right}" y="{base}" text-anchor="end" class="muted">{share:.2}%</text>
  </g>"##
    )
    .unwrap();
  }
  svg.push_str("</svg>\n");
  Ok(RenderedBarSvg {
    svg,
    width,
    height,
    plotted_rows: total,
    categories,
  })
}

#[cfg(test)]
mod tests {
  use super::*;
  #[test]
  fn blank_labels_collisions_and_duplicate_casts_get_unique_display_labels() {
    let rows = [
      "",
      "\"\"",
      "A",
      "A",
      "A [value]",
      "A [value; 2]",
      " leading",
      "a\tb",
    ]
    .iter()
    .map(|s| (Some(s.to_string()), 1))
    .collect::<Vec<_>>();
    let plot = render_bar_svg("X", 8, rows).unwrap();
    let unique = plot
      .categories
      .iter()
      .map(|c| c.label.as_str())
      .collect::<BTreeSet<_>>();
    assert_eq!(unique.len(), 8);
    assert!(unique.contains("A [value; 3]") && unique.contains("A [value; 4]"));
    assert!(unique.contains("\" leading\"") && unique.contains("\"a\\tb\""));
    assert_eq!(plot.svg.matches("12.50%").count(), 8);
    assert_eq!(plot.svg.matches(r#"width="59""#).count(), 8);
  }
  #[test]
  fn chart_validates_nonempty_counts_before_drawing() {
    assert!(render_bar_svg("x", 1, vec![]).is_err());
    assert!(render_bar_svg("x", 5, vec![(None, 0)]).is_err());
    assert!(render_bar_svg("x", 5, vec![(None, 6)]).is_err());
    assert!(render_bar_svg("x", u64::MAX, vec![(Some("a".into()), u64::MAX), (None, 1)]).is_err());
    assert!(render_bar_svg("bad\u{b}", 1, vec![(None, 1)]).is_err());
    assert!(render_bar_svg("x", 61, vec![(None, 1); 61]).is_err());
  }
}
