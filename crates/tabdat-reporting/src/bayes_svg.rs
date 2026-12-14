//! Chain diagnostics from retained, original-unit draws. Pure SVG generation.
use crate::scatter_svg::{Domain, label, xml};
use std::fmt::Write;
use tabdat_domain::{BayesPlotKind, HistogramBinResult};
use tabdat_stats::{BayesMcmcEstimate, BayesMcmcMetrics, BayesMcmcResult, posterior_chain_acf};

const WIDTH: u32 = 1100;
const PANEL: u32 = 242;
const HEADER: u32 = 126;
const X: f64 = 306.;
const W: f64 = 754.;
const H: f64 = 150.;
const COLORS: [&str; 8] = [
  "#087c80", "#d66625", "#5755b4", "#b03775", "#557d20", "#1971c2", "#885329", "#715478",
];
const MAX_TRACE_POINTS: usize = 250_000;

pub struct RenderedBayesSvg {
  pub svg: String,
  pub width: u32,
  pub height: u32,
  pub bins: Option<usize>,
  pub max_lag: Option<usize>,
  pub constant_chain_count: usize,
}

fn short(text: &str, max: usize) -> Result<String, String> {
  if text.chars().count() <= max {
    return xml(text);
  }
  xml(&format!(
    "{}…",
    text.chars().take(max - 1).collect::<String>()
  ))
}

fn number(v: f64) -> String {
  if v != 0. && !(0.0001..1e5).contains(&v.abs()) {
    format!("{v:.3e}")
  } else {
    let text = format!("{v:.5}");
    let s = text.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" { "0".into() } else { s.into() }
  }
}

fn histogram(chains: &[Vec<f64>], count: usize) -> Result<Vec<HistogramBinResult>, String> {
  let (mut lo, mut hi) = chains
    .iter()
    .flatten()
    .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), &v| {
      (a.min(v), b.max(v))
    });
  if lo == hi {
    lo -= 0.5;
    hi += 0.5;
  }
  let span = hi - lo;
  let edges = (0..count)
    .map(|k| lo + span * (k as f64 / count as f64))
    .chain([hi])
    .collect::<Vec<_>>();
  if !span.is_finite() || edges.windows(2).any(|v| v[0] >= v[1]) {
    return Err("posterior bin edges cannot be represented".into());
  }
  let mut counts = vec![0_usize; count];
  for v in chains.iter().flatten() {
    let bin = edges
      .partition_point(|e| e <= v)
      .saturating_sub(1)
      .min(count - 1);
    counts[bin] += 1;
  }
  let total = counts.iter().sum::<usize>() as f64;
  edges
    .windows(2)
    .zip(counts)
    .map(|(v, count)| {
      let density = (count as f64 / total) / (v[1] - v[0]);
      if !density.is_finite() || (count > 0 && density <= 0.) {
        return Err("posterior density cannot be represented".into());
      }
      Ok(HistogramBinResult {
        lower: v[0],
        upper: v[1],
        count,
        density,
      })
    })
    .collect()
}

struct Axes {
  top: f64,
  x: Domain,
  y: Domain,
}

impl Axes {
  fn px(&self, v: f64) -> f64 {
    X + W * self.x.fraction(v)
  }
  fn py(&self, v: f64) -> f64 {
    self.top + H * (1. - self.y.fraction(v))
  }

  fn grid(&self, svg: &mut String, kind: BayesPlotKind) -> Result<(), String> {
    let bottom = self.top + H;
    let role = match kind {
      BayesPlotKind::Trace => "Retained draw",
      BayesPlotKind::Density => "Parameter value",
      BayesPlotKind::Autocorrelation => "Lag",
    };
    let ticks = |axis: Domain, integer: bool| -> Result<Vec<(f64, String)>, String> {
      let mut out = Vec::new();
      let divisions = if integer && axis.high == 30. { 6 } else { 4 };
      for i in 0..=divisions {
        let v = if i == divisions {
          axis.high
        } else {
          axis.low + (axis.high - axis.low) * (i as f64 / divisions as f64)
        };
        let value = if integer { v.round() } else { v };
        out.push((value, number(value)));
      }
      if out.windows(2).any(|v| v[0].1 == v[1].1) {
        for (v, text) in &mut out {
          *text = format!("{v:.7e}");
        }
      }
      if out.windows(2).any(|v| v[0].1 == v[1].1) {
        return Err("axis labels lose precision, rescale the fitted variable".into());
      }
      Ok(out)
    };
    for (value, caption) in ticks(self.y, false)? {
      let y = self.py(value);
      let color = if value == 0. { "#98aab6" } else { "#dce5eb" };
      write!(svg,r#"<path d="M{X} {y}h{W}" stroke="{color}"/><text x="{}" y="{}" text-anchor="end" class="tick">{}</text>"#,X-12.,y+4.,caption).unwrap();
    }
    for (i, (v, caption)) in ticks(self.x, kind != BayesPlotKind::Density)?
      .into_iter()
      .enumerate()
    {
      let x = self.px(v);
      let anchor = if i == 0 {
        "start"
      } else if v == self.x.high {
        "end"
      } else {
        "middle"
      };
      write!(svg,r##"<path d="M{x} {}v{H}" stroke="#ecf1f4"/><text x="{x}" y="{}" text-anchor="{anchor}" class="tick">{}</text>"##,self.top,bottom+20.,caption).unwrap();
    }
    write!(
      svg,
      r#"<text x="{}" y="{}" class="axis" text-anchor="middle">{role}</text>"#,
      X + W / 2.,
      bottom + 42.
    )
    .unwrap();
    Ok(())
  }

  fn chain(&self, svg: &mut String, data: &[f64], index: usize, acf: bool) {
    let color = COLORS[index];
    let width = if acf { 1.7 } else { 0.9 };
    let opacity = if acf { 0.86 } else { 0.65 };
    write!(svg,r#"<path class="chain" data-chain="{}" stroke="{color}" stroke-width="{width}" stroke-opacity="{opacity}" fill="none" data-values=""#,index+1).unwrap();
    for (i, v) in data.iter().enumerate() {
      if i > 0 {
        svg.push(',');
      }
      write!(svg, "{v}").unwrap();
    }
    svg.push_str("\" d=\"");
    for (i, &v) in data.iter().enumerate() {
      write!(
        svg,
        "{}{} {}",
        if i == 0 { "M" } else { "L" },
        self.px(i as f64),
        self.py(v)
      )
      .unwrap();
    }
    svg.push_str("\"/>");
    if acf {
      for (i, &v) in data.iter().enumerate() {
        write!(
          svg,
          r#"<circle cx="{}" cy="{}" r="2.5" fill="{color}"/>"#,
          self.px(i as f64),
          self.py(v)
        )
        .unwrap();
      }
    }
  }

  fn bin(&self, svg: &mut String, b: &HistogramBinResult) {
    let x = self.px(b.lower);
    let width = self.px(b.upper) - x;
    let y = self.py(b.density);
    let height = self.py(0.) - y;
    write!(svg,r##"<rect class="bin" data-lower="{}" data-upper="{}" data-count="{}" data-density="{}" x="{x}" y="{y}" width="{width}" height="{height}" fill="#117c80" stroke="white" stroke-width="1"/>"##,b.lower,b.upper,b.count,b.density).unwrap();
  }
}

fn summary(
  svg: &mut String,
  top: f64,
  e: &BayesMcmcEstimate,
  d: &BayesMcmcMetrics,
  constant: bool,
) -> Result<(), String> {
  let name = label(&e.name)?;
  // Keep short qualified intercept names readable in the existing gutter.
  let (font_size, limit) = if e.name.chars().count() > 12 {
    (15, 14)
  } else {
    (18, 12)
  };
  write!(svg,r##"<text x="38" y="{}" font-size="{font_size}" font-weight="700" fill="#153448"><title>{name}</title>{}</text>"##,top+10.,short(&e.name,limit)?).unwrap();
  for (i, (caption, val)) in [
    ("Mean", Some(e.mean)),
    ("SD", Some(e.sd)),
    ("R-hat", d.r_hat),
    ("Bulk ESS", d.ess_bulk),
    ("Tail ESS", d.ess_tail),
  ]
  .into_iter()
  .enumerate()
  {
    let y = top + 39. + i as f64 * 23.;
    let text = val
      .map(|v| if i > 2 { format!("{v:.1}") } else { number(v) })
      .unwrap_or_else(|| "NA".into());
    write!(svg,r#"<text x="38" y="{y}" class="caption">{caption}</text><text x="210" y="{y}" class="value" text-anchor="end">{text}</text>"#).unwrap();
  }
  if constant {
    write!(
      svg,
      r##"<text x="38" y="{}" font-size="12" fill="#a23b14">Constant chain detected</text>"##,
      top + 153.
    )
    .unwrap();
  }
  Ok(())
}

fn header(
  svg: &mut String,
  fit: &BayesMcmcResult,
  kind: BayesPlotKind,
  height: u32,
) -> Result<(), String> {
  let (heading, detail) = match kind {
    BayesPlotKind::Trace => ("Trace", "Retained iterations by chain"),
    BayesPlotKind::Density => ("Posterior density", "Equal-width histogram across chains"),
    BayesPlotKind::Autocorrelation => ("Autocorrelation", "Within-chain correlation by lag"),
  };
  let outcome = label(&fit.outcome)?;
  let model = match fit.command_name.as_str() {
    "regress" => "Gaussian regression",
    "logit" => "Bernoulli logit",
    "sureg" => "Paired Gaussian regression",
    _ => return Err("unknown posterior model".into()),
  };
  write!(svg,r##"<svg xmlns="http://www.w3.org/2000/svg" width="{WIDTH}" height="{height}" viewBox="0 0 {WIDTH} {height}" role="img" aria-labelledby="title description" data-kind="{}" data-chains="{}" data-draws="{}" data-thin="{}" data-seed="{}">
  <title id="title">{heading} for {outcome}</title>
  <desc id="description">{detail}. {model}. Parameter summaries use all retained draws.</desc>
  <style>text{{font-family:Helvetica,Arial,sans-serif;font-variant-numeric:tabular-nums}}.tick{{font-size:12px;fill:#425769}}.caption{{fill:#577080;font-size:14px}}.value{{font-size:14px;fill:#153448;font-weight:600}}.axis{{font-size:13px;fill:#385467}}</style>
  <rect width="{WIDTH}" height="{height}" fill="#ffffff"/>
  <rect width="{WIDTH}" height="5" fill="#087c80"/>
  <text x="38" y="47" font-size="25" font-weight="700" fill="#153448">{heading}</text>
  <text x="38" y="73" class="caption">{model} &#183; {}</text>
  <text x="1060" y="43" text-anchor="end" font-size="15" font-weight="600" fill="#153448">Chains {} &#183; Retained per chain {}</text>
  <text x="1060" y="68" text-anchor="end" class="caption">Burn-in {} &#183; Thin {} &#183; Seed {}</text>"##,
  kind.as_str(),fit.chains,fit.draws,fit.thin,fit.seed,short(&fit.outcome,32)?,fit.chains,fit.draws,fit.burnin,fit.thin,fit.seed).unwrap();
  if kind == BayesPlotKind::Density {
    svg.push_str(r#"<text x="38" y="103" class="axis">Pooled draws &#183; Bar area represents posterior mass</text>"#);
  } else {
    for (i, color) in COLORS.iter().take(fit.chains).enumerate() {
      let x = 38 + 119 * i;
      write!(svg,r#"<path d="M{x} 100h25" stroke="{color}" stroke-width="3"/><text x="{}" y="104" class="axis">Chain {}</text>"#,x+32,i+1).unwrap();
    }
  }
  Ok(())
}

pub fn render_bayes_svg(
  fit: &BayesMcmcResult,
  kind: BayesPlotKind,
) -> Result<RenderedBayesSvg, String> {
  let p = fit.estimates.len();
  if !(1..=25).contains(&p)
    || fit.diagnostics.len() != p
    || fit
      .estimates
      .iter()
      .any(|v| !v.mean.is_finite() || !v.sd.is_finite() || v.sd < 0.)
    || fit.diagnostics.iter().any(|m| {
      [m.r_hat, m.ess_bulk, m.ess_tail]
        .into_iter()
        .flatten()
        .any(|v| !v.is_finite())
    })
    || !(1..=8).contains(&fit.chains)
    || !(12..=100_000).contains(&fit.draws)
    || (fit.sur.is_none() && fit.draws > 10_000)
    || fit.chains * fit.draws > 100_000
    || fit.samples.len() != fit.chains
    || fit.samples.iter().any(|c| {
      c.len() != fit.draws
        || c
          .iter()
          .any(|b| b.len() != p || b.iter().any(|v| !v.is_finite()))
    })
  {
    return Err("invalid retained MCMC draws".into());
  }
  let total = fit.chains * fit.draws;
  if kind == BayesPlotKind::Trace && p * total > MAX_TRACE_POINTS {
    return Err("trace exceeds 250000 points, use fewer retained draws".into());
  }
  let height = HEADER + PANEL * p as u32;
  let bins = (kind == BayesPlotKind::Density).then(|| (total / 2).clamp(5, 30));
  let max_lag = (kind == BayesPlotKind::Autocorrelation).then(|| (fit.draws - 1).min(30));
  let mut constant_chain_count = 0;
  let mut svg = String::new();
  header(&mut svg, fit, kind, height)?;
  for (j, (estimate, metrics)) in fit.estimates.iter().zip(&fit.diagnostics).enumerate() {
    let top = f64::from(HEADER + PANEL * j as u32) + 28.;
    let mut chains = fit
      .samples
      .iter()
      .map(|c| c.iter().map(|row| row[j]).collect::<Vec<_>>())
      .collect::<Vec<_>>();
    let flat = chains
      .iter()
      .filter(|c| c.iter().all(|v| *v == c[0]))
      .count();
    constant_chain_count += flat;
    let mut bars = Vec::new();
    let (x, y) = if let Some(n) = bins {
      bars = histogram(&chains, n)?;
      let high = bars.iter().map(|b| b.density).fold(0., f64::max);
      (
        Domain {
          low: bars[0].lower,
          high: bars[n - 1].upper,
        },
        Domain { low: 0., high },
      )
    } else if let Some(last) = max_lag {
      for chain in &mut chains {
        *chain = posterior_chain_acf(chain).map_err(|e| e.to_string())?;
      }
      (
        Domain {
          low: 0.,
          high: last as f64,
        },
        Domain { low: -1., high: 1. },
      )
    } else {
      (
        Domain {
          low: 0.,
          high: (fit.draws - 1) as f64,
        },
        Domain::padded(chains.iter().flatten().copied())?,
      )
    };
    let axes = Axes { top, x, y };
    write!(svg,r##"<g class="panel" data-parameter="{}" data-x-min="{}" data-x-max="{}" data-y-min="{}" data-y-max="{}" data-left="{X}" data-top="{top}" data-width="{W}" data-height="{H}"><path d="M38 {}H1060" stroke="#cddce5"/>"##,
      label(&estimate.name)?,x.low,x.high,y.low,y.high,top-28.).unwrap();
    summary(&mut svg, top, estimate, metrics, flat > 0)?;
    axes.grid(&mut svg, kind)?;
    if bins.is_some() {
      for b in &bars {
        axes.bin(&mut svg, b);
      }
    } else {
      for (i, chain) in chains.iter().enumerate() {
        axes.chain(&mut svg, chain, i, max_lag.is_some());
      }
    }
    svg.push_str("</g>\n");
  }
  svg.push_str("</svg>\n");
  Ok(RenderedBayesSvg {
    svg,
    width: WIDTH,
    height,
    bins,
    max_lag,
    constant_chain_count,
  })
}

#[cfg(test)]
mod tests {
  use super::*;
  use tabdat_stats::{BayesMcmcOptions, EstimationProblem, fit_bayes_gaussian};

  fn small_fit() -> BayesMcmcResult {
    let data = EstimationProblem::new(
      "y",
      vec!["x".into()],
      vec![1., 4., 2., 4.],
      vec![vec![1.], vec![2.], vec![3.], vec![4.]],
    )
    .unwrap();
    fit_bayes_gaussian(
      &data,
      &BayesMcmcOptions {
        draws: 12,
        chains: 1,
        burnin: 2,
        ..Default::default()
      },
    )
    .unwrap()
  }

  #[test]
  fn histogram_pools_chains_uses_left_edges_and_includes_the_maximum() {
    let bars = histogram(&[vec![-1., 0., 1.], vec![1., 2., 3.]], 4).unwrap();
    assert_eq!(
      bars.iter().map(|b| b.count).collect::<Vec<_>>(),
      [1, 1, 2, 2]
    );
    let area = bars
      .iter()
      .map(|b| b.density * (b.upper - b.lower))
      .sum::<f64>();
    assert!((area - 1.).abs() < 1e-15);
    let constant = histogram(&[vec![5.; 12]], 6).unwrap();
    assert_eq!(
      (constant[0].lower, constant[5].upper, constant[3].count),
      (4.5, 5.5, 12)
    );
    assert!(histogram(&[vec![-f64::MAX, f64::MAX]], 6).is_err());
    assert!(histogram(&[vec![1., 1. + f64::EPSILON]], 6).is_err());
  }

  #[test]
  fn constant_chains_are_marked_even_for_nonbinary_decimals() {
    let mut fit = small_fit();
    for row in &mut fit.samples[0] {
      row[1] = 0.1;
    }
    for kind in [
      BayesPlotKind::Trace,
      BayesPlotKind::Density,
      BayesPlotKind::Autocorrelation,
    ] {
      let p = render_bayes_svg(&fit, kind).unwrap();
      assert_eq!(p.constant_chain_count, 1);
      assert_eq!(p.svg.matches("Constant chain detected").count(), 1);
      if kind == BayesPlotKind::Autocorrelation {
        assert!(p.svg.contains(r#"data-values="1,0,0,0,0,0,0,0,0,0,0,0""#));
      }
    }
  }

  #[test]
  fn rendering_rejects_inconsistent_samples_unreadable_labels_and_unrepresentable_ticks() {
    let mut fit = small_fit();
    let rejected =
      |fit: &BayesMcmcResult| assert!(render_bayes_svg(fit, BayesPlotKind::Trace).is_err());
    fit.samples[0][0][0] = f64::NAN;
    rejected(&fit);
    fit.samples[0][0][0] = 1.;
    fit.estimates[0].name = "bad\u{b}".into();
    rejected(&fit);
    fit.estimates[0].name = "x".repeat(81);
    rejected(&fit);
    fit.estimates[0].name = "Intercept".into();
    for (i, row) in fit.samples[0].iter_mut().enumerate() {
      row[1] = 1. + 1e-12 * i as f64;
    }
    rejected(&fit);
    fit.samples[0][0].pop();
    rejected(&fit);
    fit.samples[0].pop();
    rejected(&fit);
  }

  #[test]
  fn large_traces_fail_before_rendering_but_pooled_histograms_stay_available() {
    let mut fit = small_fit();
    fit.chains = 8;
    fit.draws = 4000;
    fit.estimates.resize(8, fit.estimates[0].clone());
    fit.diagnostics.resize(8, fit.diagnostics[0].clone());
    fit.samples = vec![vec![vec![0.; 8]; fit.draws]; fit.chains];
    let error = render_bayes_svg(&fit, BayesPlotKind::Trace).err().unwrap();
    assert!(error.contains("250000"));
    let density = render_bayes_svg(&fit, BayesPlotKind::Density).unwrap();
    assert_eq!(density.constant_chain_count, 64);
    assert_eq!(density.bins, Some(30));
  }
}
