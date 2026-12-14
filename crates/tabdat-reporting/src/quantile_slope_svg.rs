use crate::scatter_svg::{Domain, label as checked_label, line_ticks, tick};
use std::fmt::Write;
use tabdat_stats::{GRID_SUP_T_METHOD, POINTWISE_NORMAL_METHOD, QuantileSlopeBandResult};

const WIDTH: u32 = 900;
const HEIGHT: u32 = 660;
const LEFT: f64 = 90.0;
const TOP: f64 = 75.0;
const PLOT_WIDTH: f64 = 730.0;
const PLOT_HEIGHT: f64 = 400.0;

#[derive(Debug, Clone)]
pub struct RenderedQuantileSlopeSvg {
  /// Complete standalone document, returned only after all labels and domains validate.
  pub svg: String,
  /// SVG width in user units.
  pub width: u32,
  /// SVG height in user units.
  pub height: u32,
}

#[derive(Clone, Copy)]
struct SeriesStyle {
  name: &'static str,
  color: &'static str,
  dash: &'static str,
}

fn map_x(domain: Domain, value: f64) -> f64 {
  LEFT + PLOT_WIDTH * domain.fraction(value)
}

fn map_y(domain: Domain, value: f64) -> f64 {
  TOP + PLOT_HEIGHT * (1.0 - domain.fraction(value))
}

/// Build a standalone coefficient plot without writing files or changing state.
///
/// Raw quantile and coefficient values are embedded on each series so callers
/// can independently verify the rendered screen coordinates. Invalid bands,
/// domains, labels or XML characters return an error before a document is
/// returned.
pub fn render_quantile_slope_svg(
  result: &QuantileSlopeBandResult,
  title: Option<&str>,
) -> Result<RenderedQuantileSlopeSvg, String> {
  if result.points.len() < 2
    || result.quantiles.len() != result.points.len()
    || result
      .points
      .iter()
      .zip(&result.quantiles)
      .any(|(point, quantile)| {
        point.quantile != *quantile
          || !point.quantile.is_finite()
          || !(0.05..=0.95).contains(&point.quantile)
          || !point.estimate.is_finite()
          || !point.standard_error.is_finite()
          || point.standard_error < 0.0
          || !point.lower.is_finite()
          || !point.upper.is_finite()
          || point.lower > point.estimate
          || point.estimate > point.upper
      })
    || result.quantiles.windows(2).any(|pair| pair[0] >= pair[1])
    || !result.ols_coefficient.is_finite()
  {
    return Err("quantile slope plot requires two or more ordered finite band estimates".into());
  }
  let title = checked_label(title.unwrap_or("Slope Estimates as Quantile Varies"))?;
  let outcome = checked_label(&result.outcome)?;
  let coefficient = checked_label(&result.coefficient)?;
  let x_domain = Domain::padded(result.quantiles.iter().copied())?;
  let y_domain = Domain::padded(
    result
      .points
      .iter()
      .flat_map(|point| [point.lower, point.estimate, point.upper])
      .chain([result.ols_coefficient]),
  )?;

  let joint = result.simultaneous_coverage;
  let method = if joint {
    GRID_SUP_T_METHOD
  } else {
    POINTWISE_NORMAL_METHOD
  };
  if result.band_method != method
    || !result.critical_value.is_finite()
    || result.critical_value <= 0.
    || result.confidence_level != 95.
    || (!joint && result.critical_value != 1.96)
    || result.cluster_count.is_some() != result.cluster_variable.is_some()
  {
    return Err("inconsistent slope-band calibration".into());
  }
  let calibration = if joint {
    "Approximate 95% simultaneous sup-t bands for one slope on the requested quantile grid only. Lines connect the evaluated points."
  } else {
    "Pointwise 95% normal-approximation coefficient bands, estimate plus or minus 1.96 bootstrap standard errors. No simultaneous-coverage guarantee."
  };
  let sampling = if let (Some(key), Some(groups)) = (&result.cluster_variable, result.cluster_count)
  {
    format!(
      "Whole-cluster pairs, {} groups on {}.",
      groups,
      checked_label(key)?
    )
  } else {
    "IID row pairs.".to_owned()
  };
  let extended = joint || result.cluster_count.is_some();
  let (extra, description) = if extended {
    let value = result.critical_value;
    (
      format!(
        " data-critical-value=\"{value:e}\" data-replications=\"{}\"",
        result.replications
      ),
      format!("{calibration} {sampling} Critical value {value}."),
    )
  } else {
    (String::new(), calibration.to_owned())
  };
  let mut svg = format!(
    "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{WIDTH}\" height=\"{HEIGHT}\" viewBox=\"0 0 {WIDTH} {HEIGHT}\" role=\"img\" aria-labelledby=\"plot-title plot-description\" data-x-min=\"{:e}\" data-x-max=\"{:e}\" data-y-min=\"{:e}\" data-y-max=\"{:e}\" data-plot-left=\"{LEFT}\" data-plot-top=\"{TOP}\" data-plot-width=\"{PLOT_WIDTH}\" data-plot-height=\"{PLOT_HEIGHT}\" data-point-count=\"{}\" data-outcome=\"{outcome}\" data-coefficient=\"{coefficient}\" data-band-method=\"{method}\" data-simultaneous-coverage=\"{joint}\"{extra}><title id=\"plot-title\">{title}</title><desc id=\"plot-description\">{description} Outcome {outcome}; coefficient {coefficient}.</desc><rect width=\"100%\" height=\"100%\" fill=\"white\"/><g font-family=\"sans-serif\" font-size=\"12\" fill=\"#222\">",
    x_domain.low,
    x_domain.high,
    y_domain.low,
    y_domain.high,
    result.points.len()
  );
  writeln!(
    svg,
    "<text x=\"450\" y=\"30\" text-anchor=\"middle\" font-size=\"18\">{title}</text>"
  )
  .unwrap();
  if extended {
    let label = if joint {
      "95% simultaneous at marked quantiles"
    } else {
      "Pointwise 95% bands"
    };
    let unit = result.cluster_count.map_or_else(
      || "IID row pairs".to_owned(),
      |g| format!("{g} whole groups"),
    );
    writeln!(
      svg,
      "<text x=\"450\" y=\"54\" text-anchor=\"middle\" font-size=\"13\" fill=\"#374b60\">{label}  ·  {unit}  ·  {} draws  ·  critical value {:.3}</text>",
      result.replications, result.critical_value
    ).unwrap();
  }
  if extended {
    grid_axes(&mut svg, x_domain, y_domain, &result.quantiles);
  } else {
    for index in 0..=5 {
      let fraction = f64::from(index) / 5.0;
      let (x, y) = (
        LEFT + PLOT_WIDTH * fraction,
        TOP + PLOT_HEIGHT * (1.0 - fraction),
      );
      writeln!(
      svg,
      "<path d=\"M{LEFT} {y}h{PLOT_WIDTH}M{x} {TOP}v{PLOT_HEIGHT}\" fill=\"none\" stroke=\"#ddd\"/>"
    )
    .unwrap();
      writeln!(
      svg,
      "<text x=\"{}\" y=\"{}\" text-anchor=\"end\">{}</text><text x=\"{x}\" y=\"{}\" text-anchor=\"middle\">{}</text>",
      LEFT - 8.0,
      y + 4.0,
      tick(y_domain.low + (y_domain.high - y_domain.low) * fraction),
      TOP + PLOT_HEIGHT + 20.0,
      tick(x_domain.low + (x_domain.high - x_domain.low) * fraction)
    )
    .unwrap();
    }
  }
  writeln!(
    svg,
    "<path d=\"M{LEFT} {TOP}v{PLOT_HEIGHT}h{PLOT_WIDTH}\" fill=\"none\" stroke=\"#444\"/><text x=\"455\" y=\"525\" text-anchor=\"middle\">Quantile</text><text transform=\"translate(20 275) rotate(-90)\" text-anchor=\"middle\">Slope and confidence bands</text>"
  )
  .unwrap();

  if joint {
    // Mark the finite family explicitly. Connecting lines are visual guides.
    for point in &result.points {
      let x = map_x(x_domain, point.quantile);
      let top = map_y(y_domain, point.upper);
      let bottom = map_y(y_domain, point.lower);
      writeln!(svg,
        "<path class=\"grid-interval\" d=\"M{x} {top}V{bottom}\" stroke=\"#9ecae0\" stroke-width=\"3\"/>"
      ).unwrap();
    }
  }
  for (style, value) in [
    (
      SeriesStyle {
        name: "upper_95_band",
        color: "#999999",
        dash: "5 3",
      },
      result
        .points
        .iter()
        .map(|point| point.upper)
        .collect::<Vec<_>>(),
    ),
    (
      SeriesStyle {
        name: "quantile_slope",
        color: "#0072B2",
        dash: "none",
      },
      result
        .points
        .iter()
        .map(|point| point.estimate)
        .collect::<Vec<_>>(),
    ),
    (
      SeriesStyle {
        name: "lower_95_band",
        color: "#999999",
        dash: "5 3",
      },
      result
        .points
        .iter()
        .map(|point| point.lower)
        .collect::<Vec<_>>(),
    ),
  ] {
    write_series(
      &mut svg,
      style,
      &result.quantiles,
      &value,
      x_domain,
      y_domain,
    );
  }
  let ols_x = [result.quantiles[0], *result.quantiles.last().unwrap()];
  let ols_y = [result.ols_coefficient; 2];
  write_series(
    &mut svg,
    SeriesStyle {
      name: "ols_slope",
      color: "#D55E00",
      dash: "8 4",
    },
    &ols_x,
    &ols_y,
    x_domain,
    y_domain,
  );

  if joint {
    for p in &result.points {
      writeln!(
        svg, "<circle class=\"grid-estimate\" cx=\"{}\" cy=\"{}\" r=\"4\" fill=\"#0072B2\" stroke=\"white\"><title>Quantile {} · {:.5} [{:.5}, {:.5}]</title></circle>",
        map_x(x_domain, p.quantile), map_y(y_domain, p.estimate), p.quantile, p.estimate, p.lower, p.upper
      ).unwrap();
    }
  }

  for (index, (name, color, dash)) in [
    ("Upper 95% confidence band", "#999999", "5 3"),
    ("Quantile slope coefficient", "#0072B2", "none"),
    ("Lower 95% confidence band", "#999999", "5 3"),
    ("OLS slope coefficient", "#D55E00", "8 4"),
  ]
  .into_iter()
  .enumerate()
  {
    let y = 555 + index * 20;
    writeln!(
      svg,
      "<path d=\"M90 {y}h25\" stroke=\"{color}\" stroke-width=\"2\" stroke-dasharray=\"{dash}\"/><text x=\"125\" y=\"{}\">{}</text>",
      y + 4,
      checked_label(name)?
    )
    .unwrap();
  }
  svg.push_str("</g></svg>");
  Ok(RenderedQuantileSlopeSvg {
    svg,
    width: WIDTH,
    height: HEIGHT,
  })
}

// Show the actual grid. Skip only labels that would overlap, keeping a
// tick and a full-precision tooltip for every requested quantile.
fn grid_axes(svg: &mut String, xd: Domain, yd: Domain, quantiles: &[f64]) {
  let mut edge = 0.;
  let bottom = TOP + PLOT_HEIGHT;
  for &tau in quantiles {
    let x = map_x(xd, tau);
    let label = tau.to_string();
    let half = 3.6 * label.len() as f64;
    writeln!(
      svg,
      "<path d=\"M{x} {bottom}v5\" stroke=\"#444\"><title>{label}</title></path>"
    )
    .unwrap();
    if x - half >= edge && x + half < f64::from(WIDTH) {
      writeln!(
        svg,
        "<text class=\"grid-quantile\" x=\"{x}\" y=\"{}\" text-anchor=\"middle\">{label}</text>",
        bottom + 20.
      )
      .unwrap();
      edge = x + half + 5.;
    }
  }
  let values = line_ticks(yd);
  let precise = values.windows(2).any(|pair| tick(pair[0]) == tick(pair[1]));
  for value in values {
    let y = map_y(yd, value);
    let label = if precise {
      format!("{value:e}")
    } else {
      tick(value)
    };
    let color = if value == 0. { "#899baa" } else { "#e0e5e9" };
    let fit = if label.len() > 8 {
      " textLength=\"55\" lengthAdjust=\"spacingAndGlyphs\""
    } else {
      ""
    };
    writeln!(svg,
      "<path d=\"M{LEFT} {y}h{PLOT_WIDTH}\" stroke=\"{color}\"/><text x=\"{}\" y=\"{}\" text-anchor=\"end\"{fit}>{label}</text>",
      LEFT - 8., y + 4.
    ).unwrap();
  }
}

fn write_series(
  svg: &mut String,
  style: SeriesStyle,
  quantiles: &[f64],
  values: &[f64],
  x_domain: Domain,
  y_domain: Domain,
) {
  let x_values = quantiles
    .iter()
    .map(|value| format!("{value:e}"))
    .collect::<Vec<_>>();
  let y_values = values
    .iter()
    .map(|value| format!("{value:e}"))
    .collect::<Vec<_>>();
  let path = quantiles
    .iter()
    .zip(values)
    .enumerate()
    .map(|(index, (x, y))| {
      format!(
        "{}{} {}",
        if index == 0 { "M" } else { "L" },
        map_x(x_domain, *x),
        map_y(y_domain, *y)
      )
    })
    .collect::<Vec<_>>()
    .join("");
  writeln!(
    svg,
    "<path class=\"quantile-slope-series\" data-series=\"{}\" data-quantile-values=\"{}\" data-coefficient-values=\"{}\" d=\"{path}\" fill=\"none\" stroke=\"{}\" stroke-width=\"2\" stroke-dasharray=\"{}\"/>",
    style.name,
    x_values.join(","),
    y_values.join(","),
    style.color,
    style.dash
  )
  .unwrap();
}
