//! Deterministic, dependency-free SVG rendering for native histograms.

use std::fmt::Write;

use tabdat_domain::{HistogramBinResult, KernelDensityResult};

pub const HISTOGRAM_WIDTH: u32 = 900;
pub const HISTOGRAM_HEIGHT: u32 = 560;

const LEFT: f64 = 85.0;
const RIGHT: f64 = 25.0;
const TOP: f64 = 65.0;
const BOTTOM: f64 = 70.0;
const PLOT_WIDTH: f64 = HISTOGRAM_WIDTH as f64 - LEFT - RIGHT;
const PLOT_HEIGHT: f64 = HISTOGRAM_HEIGHT as f64 - TOP - BOTTOM;

fn xml_escape(value: &str) -> String {
  let mut escaped = String::new();
  for character in value.chars() {
    match character {
      '&' => escaped.push_str("&amp;"),
      '<' => escaped.push_str("&lt;"),
      '>' => escaped.push_str("&gt;"),
      '"' => escaped.push_str("&quot;"),
      '\'' => escaped.push_str("&apos;"),
      '\t' => escaped.push_str("&#x9;"),
      '\n' => escaped.push_str("&#xA;"),
      '\r' => escaped.push_str("&#xD;"),
      character
        if ('\u{20}'..='\u{d7ff}').contains(&character)
          || ('\u{e000}'..='\u{fffd}').contains(&character)
          || ('\u{10000}'..='\u{10ffff}').contains(&character) =>
      {
        escaped.push(character);
      }
      _ => escaped.push('\u{fffd}'),
    }
  }
  escaped
}

fn tick(value: f64) -> String {
  if value != 0.0 && (value.abs() < 0.01 || value.abs() >= 1e4) {
    format!("{value:.2e}")
  } else {
    let text = format!("{value:.3}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if text == "-0" {
      "0".into()
    } else {
      text.into()
    }
  }
}

fn bar_x(edge: f64, minimum: f64, span: f64) -> f64 {
  LEFT + PLOT_WIDTH * ((edge - minimum) / span)
}

/// Render ordered histogram bins as a standalone SVG document.
///
/// The caller owns histogram validation. In particular, bins are expected to
/// be nonempty, finite, strictly ordered and touching, with finite nonnegative
/// densities. Rectangles deliberately have no stroke or inter-bar gap so a
/// continuous histogram interval is not visually broken at bin boundaries.
pub fn render_histogram_svg(label: &str, bins: &[HistogramBinResult], density: bool) -> String {
  render_histogram_with_overlay(label, bins, density, false, None)
}

/// Render an optional continuous density on the same vertical scale as the
/// bars. Discrete ticks mark observed integer positions, including gaps.
pub fn render_histogram_with_overlay(
  label: &str,
  bins: &[HistogramBinResult],
  density: bool,
  discrete: bool,
  kernel: Option<&KernelDensityResult>,
) -> String {
  let density = density || kernel.is_some();
  let title_label = xml_escape(label);
  let title = format!("Histogram of {title_label}");
  let y_label = if density { "Density" } else { "Count" };

  // Native execution guarantees a valid nonempty domain. Keep a deterministic
  // fallback for direct callers so a malformed value cannot panic the report.
  let (minimum, maximum) = match (bins.first(), bins.last()) {
    (Some(first), Some(last)) => (first.lower, last.upper),
    _ => (0.0, 1.0),
  };
  let span = maximum - minimum;
  let span = if span.is_finite() && span > 0.0 {
    span
  } else {
    1.0
  };
  let maximum_value = bins
    .iter()
    .map(|bin| {
      if density {
        bin.density
      } else {
        bin.count as f64
      }
    })
    .chain(
      kernel
        .into_iter()
        .flat_map(|curve| curve.points.iter().map(|p| p.density)),
    )
    .filter(|value| value.is_finite() && *value >= 0.0)
    .fold(0.0, f64::max);
  let y_maximum = if maximum_value > 0.0 {
    maximum_value
  } else {
    1.0
  };
  let baseline = TOP + PLOT_HEIGHT;
  let y = |value: f64| baseline - PLOT_HEIGHT * (value / y_maximum).clamp(0.0, 1.0);

  let overlay_description = kernel.map_or_else(String::new, |curve| {
    format!(
      " Epanechnikov density overlay with bandwidth {} and no boundary correction.",
      curve.bandwidth
    )
  });
  let mut svg = format!(
    "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{HISTOGRAM_WIDTH}\" height=\"{HISTOGRAM_HEIGHT}\" viewBox=\"0 0 {HISTOGRAM_WIDTH} {HISTOGRAM_HEIGHT}\" role=\"img\" aria-labelledby=\"histogram-title histogram-description\" data-bin-count=\"{}\" data-density=\"{}\"><title id=\"histogram-title\">{title}</title><desc id=\"histogram-description\">Ordered touching histogram bins for {title_label}; vertical axis is {y_label}.{overlay_description}</desc><rect width=\"100%\" height=\"100%\" fill=\"white\"/><g font-family=\"sans-serif\" font-size=\"12\" fill=\"#222\">",
    bins.len(),
    density
  );

  writeln!(
    svg,
    "<text x=\"450\" y=\"30\" text-anchor=\"middle\" font-size=\"18\">{title}</text>"
  )
  .unwrap();

  if let Some(curve) = kernel {
    let h = curve.bandwidth;
    let bandwidth = if (0.001..1e4).contains(&h) {
      format!("{h:.5}")
    } else {
      format!("{h:.4e}")
    };
    writeln!(
      svg,
      r##"<rect x="282" y="43" width="16" height="10" fill="#0072B2"/><text x="305" y="53">Histogram</text><path d="M396 48h22" stroke="#C24B00" stroke-width="2.2"/><text x="425" y="53">Epanechnikov density (h = {bandwidth})</text>"##
    ).unwrap();
  }

  for index in 0..=5 {
    let fraction = f64::from(index) / 5.0;
    let x = LEFT + PLOT_WIDTH * fraction;
    let y_position = baseline - PLOT_HEIGHT * fraction;
    let x_value = minimum + span * fraction;
    let y_value = y_maximum * fraction;
    if discrete && !bins.is_empty() {
      writeln!(
        svg,
        r##"<path d="M{LEFT} {y_position}h{PLOT_WIDTH}" stroke="#ddd"/><text x="{}" y="{}" text-anchor="end">{}</text>"##,
        LEFT - 8.0,
        y_position + 4.0,
        tick(y_value)
      ).unwrap();
      let last = bins.len() - 1;
      if index as usize <= last {
        let bin = (index as usize * last).div_ceil(last.clamp(1, 5));
        let centre = bins[bin].lower + 0.5;
        let x = bar_x(centre, minimum, span);
        let anchor = if x > HISTOGRAM_WIDTH as f64 - 62.0 && centre.abs() >= 10000.0 {
          "end"
        } else {
          "middle"
        };
        writeln!(
          svg,
          r##"<path d="M{x} {baseline}v5" stroke="#444"/><text x="{x}" y="{}" text-anchor="{anchor}">{centre:.0}</text>"##,
          baseline + 20.0
        ).unwrap();
      }
      continue;
    }
    writeln!(
      svg,
      "<path d=\"M{LEFT} {y_position}h{PLOT_WIDTH}M{x} {TOP}v{PLOT_HEIGHT}\" fill=\"none\" stroke=\"#ddd\"/><text x=\"{}\" y=\"{}\" text-anchor=\"end\">{}</text><text x=\"{x}\" y=\"{}\" text-anchor=\"middle\">{}</text>",
      LEFT - 8.0,
      y_position + 4.0,
      tick(y_value),
      baseline + 20.0,
      tick(x_value)
    )
    .unwrap();
  }

  writeln!(
    svg,
    "<path d=\"M{LEFT} {TOP}v{PLOT_HEIGHT}h{PLOT_WIDTH}\" fill=\"none\" stroke=\"#444\"/><text x=\"{x}\" y=\"{y}\" text-anchor=\"middle\">{title_label}</text><text transform=\"translate(20 280) rotate(-90)\" text-anchor=\"middle\">{y_label}</text>",
    x = LEFT + PLOT_WIDTH / 2.0,
    y = HISTOGRAM_HEIGHT as f64 - 20.0
  )
  .unwrap();

  for (index, bin) in bins.iter().enumerate() {
    let lower = bar_x(bin.lower, minimum, span);
    let upper = bar_x(bin.upper, minimum, span);
    let value = if density {
      bin.density
    } else {
      bin.count as f64
    };
    let top = y(value);
    writeln!(
      svg,
      "<rect class=\"histogram-bin\" data-bin-index=\"{index}\" data-count=\"{}\" data-lower=\"{:e}\" data-upper=\"{:e}\" data-density=\"{:e}\" x=\"{lower}\" y=\"{top}\" width=\"{}\" height=\"{}\" fill=\"#0072B2\"/>",
      bin.count,
      bin.lower,
      bin.upper,
      bin.density,
      upper - lower,
      baseline - top
    )
    .unwrap();
  }
  if let Some(curve) = kernel {
    write!(
      svg,
      r##"<polyline class="histogram-kdensity" data-kernel="epanechnikov" data-bandwidth="{:e}" fill="none" stroke="#C24B00" stroke-width="2.2" stroke-linejoin="round" points=""##,
      curve.bandwidth
    ).unwrap();
    for point in &curve.points {
      let x = bar_x(point.x, minimum, span);
      write!(svg, "{x},{} ", y(point.density)).unwrap();
    }
    svg.push_str("\"/>");
  }
  if discrete {
    // Full-height hit areas keep even rare counts and empty levels readable
    // in an SVG viewer without changing the visible areas of the bars.
    for bin in bins {
      let x = bar_x(bin.lower, minimum, span);
      let width = bar_x(bin.upper, minimum, span) - x;
      writeln!(
        svg,
        r#"<rect class="histogram-level" x="{x}" y="{TOP}" width="{width}" height="{PLOT_HEIGHT}" fill="transparent"><title>Value {:.0} · Count {} · {:.4}%</title></rect>"#,
        bin.lower + 0.5, bin.count, bin.density * 100.0
      ).unwrap();
    }
  }
  svg.push_str("</g></svg>");
  svg
}
