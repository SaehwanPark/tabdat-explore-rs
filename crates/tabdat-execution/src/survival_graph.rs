use crate::*;
use tabdat_io::{publish_svg, validate_svg_path};
use tabdat_reporting::survival_svg::{self, MAX_GROUPS};

fn failed(message: impl ToString) -> RuntimeError {
  RuntimeError::StsFailed(message.to_string())
}

// Four equal, short decimal ticks above the highest visible curve or limit.
fn hazard_ceiling(peak: f64) -> f64 {
  if peak == 0. {
    return 1.;
  }
  let scale = 10_f64.powf((peak / 4.).log10().floor());
  [
    1., 1.25, 1.5, 2., 2.5, 3., 3.5, 4., 5., 6., 7., 8., 9., 10., 12.5,
  ]
  .into_iter()
  .map(|step| 4. * step * scale)
  .find(|&ceiling| ceiling >= 1.005 * peak)
  .unwrap_or(peak * 1.05)
}

impl Session {
  pub(super) fn survival_graph(
    &self,
    cohort: sts::Cohort,
    options: StsGraphOptions,
    by: Option<String>,
    level: f64,
  ) -> Result<ExecutionResult, RuntimeError> {
    let path = options.saving.as_ref().map(PathBuf::from);
    if let Some(p) = &path {
      validate_svg_path(p)?;
    }
    if cohort.groups.len() > MAX_GROUPS {
      return Err(failed(format!(
        "graphs support at most {MAX_GROUPS} groups"
      )));
    }
    let curve = options.curve;
    let title = options.title.unwrap_or_else(|| {
      match curve {
        StsCurve::Survival => "Survival over time",
        StsCurve::Failure => "Failure probability over time",
        StsCurve::CumulativeHazard => "Cumulative hazard over time",
      }
      .to_owned()
    });
    let xtitle = options.xtitle.unwrap_or_else(|| {
      let name = &cohort.declaration.time_variable;
      self
        .label_metadata
        .variable_labels
        .iter()
        .find(|(s, _)| s == name)
        .map(|(_, l)| l.clone())
        .unwrap_or_else(|| name.clone())
    });
    let ytitle = options.ytitle.unwrap_or_else(|| match curve {
      StsCurve::Survival => "Survival probability".into(),
      StsCurve::Failure => "Failure probability".into(),
      StsCurve::CumulativeHazard => "Cumulative hazard".into(),
    });
    let xmax = cohort.summary.latest_exit;
    let parts = if xmax.fract() == 0. && xmax % 4. == 0. {
      4
    } else {
      5
    };
    let times = (0..=parts)
      .map(|j| {
        if j == parts {
          return xmax;
        }
        let scaled = xmax * j as f64;
        if scaled.is_finite() {
          scaled / parts as f64
        } else {
          xmax * (j as f64 / parts as f64)
        }
      })
      .collect::<Vec<_>>();
    if times.windows(2).any(|w| w[0] >= w[1]) {
      return Err(failed("time range is too small for plot ticks"));
    }
    let mut groups = Vec::new();
    for group in &cohort.groups {
      let origin = group
        .intervals
        .iter()
        .map(|r| r.entry)
        .fold(f64::INFINITY, f64::min);
      let label = match (&group.label, &by) {
        (Some(key), Some(by)) => {
          let key = if key.is_empty() || key.trim() != key || key.chars().any(char::is_control) {
            format!("{key:?}")
          } else {
            key.clone()
          };
          format!("{by} = {key}")
        }
        _ => "All subjects".into(),
      };
      // Tick zero is 0+ by convention. At positive times the denominator
      // is computed just before the events, with entry strictly earlier.
      let at_risk = times
        .iter()
        .map(|&t| {
          group
            .intervals
            .iter()
            .filter(|r| {
              if t == 0. {
                r.entry == 0.
              } else {
                r.entry < t && r.exit >= t
              }
            })
            .count()
        })
        .collect();
      groups.push(StsGraphGroup {
        label,
        origin,
        at_risk,
      });
    }
    let estimates = cohort.table(curve, level, by)?;
    let y_max = if curve == StsCurve::CumulativeHazard {
      let max = estimates
        .tables
        .iter()
        .flat_map(|t| &t.rows)
        .map(|r| {
          let e = &r.estimate;
          if options.confidence {
            e.upper.unwrap_or(e.value)
          } else {
            e.value
          }
        })
        .fold(0., f64::max);
      hazard_ceiling(max)
    } else {
      1.
    };
    let svg = path.is_some();
    let (width, height) = survival_svg::dimensions(svg, groups.len());
    let result = StsGraphResult {
      path,
      format: if svg { "svg" } else { "terminal" }.into(),
      width,
      height,
      title,
      xtitle,
      ytitle,
      confidence: options.confidence,
      y_max,
      times,
      groups,
      estimates,
    };
    survival_svg::validate(&result).map_err(failed)?;
    if let Some(path) = result.path.as_deref() {
      let image = survival_svg::render(&result).map_err(failed)?;
      publish_svg(path, &image)?;
    }
    Ok(ExecutionResult::StsGraph(Box::new(result)))
  }
}
