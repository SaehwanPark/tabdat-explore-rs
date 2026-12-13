//! Descriptive estimate / bootstrap SE ratios. The covariance and replicate
//! arrays stay in fit order. Companion lists show slopes before the intercept.
use serde_json::{Value, json};
use tabdat_stats::BootstrapCoefficient;

fn quotient(c: &BootstrapCoefficient) -> Option<f64> {
  if !c.estimate.is_finite() || !c.standard_error.is_finite() || c.standard_error <= 0.0 {
    return None;
  }
  let r = c.estimate / c.standard_error;
  (r.is_finite() && (r != 0.0 || c.estimate == 0.0)).then_some(r)
}

pub(crate) fn ratios(
  coefficients: &[BootstrapCoefficient],
  slopes: usize,
) -> impl Iterator<Item = (usize, &str, Option<f64>)> {
  // FE has slopes only. All other supported Poisson pairs fits have a
  // leading intercept. Joint RE fits append one log variance coordinate.
  let k = coefficients.len();
  let intercept = usize::from(k > slopes);
  let end = (slopes + intercept).min(k);
  (intercept..end)
    .chain(0..intercept)
    .chain(end..k)
    .map(move |i| (i, coefficients[i].name.as_str(), quotient(&coefficients[i])))
}

pub(crate) fn json_ratios(coefficients: &[BootstrapCoefficient], slopes: usize) -> Value {
  Value::Array(
    ratios(coefficients, slopes)
      .map(|(index, name, ratio)| json!({"coefficient_index":index, "name":name, "ratio":ratio}))
      .collect(),
  )
}

#[cfg(test)]
mod tests {
  use super::*;

  fn entry(name: &str, estimate: f64, standard_error: f64) -> BootstrapCoefficient {
    BootstrapCoefficient {
      name: name.into(),
      estimate,
      bootstrap_mean: 8.0,
      bias: 8.0 - estimate,
      standard_error,
      ci_lower: -3.0,
      ci_upper: 9.0,
    }
  }

  #[test]
  fn ratios_use_original_points_and_preserve_the_joint_parameter_map() {
    let c = [
      entry("_cons", -3.0, 2.0),
      entry("x", 0.0, 2.0),
      entry("z", 6.0, 3.0),
      entry("lnalpha", -0.8, 0.2),
    ];
    let expected = json!([
      {"coefficient_index":1,"name":"x","ratio":0.0},
      {"coefficient_index":2,"name":"z","ratio":2.0},
      {"coefficient_index":0,"name":"_cons","ratio":-1.5},
      {"coefficient_index":3,"name":"lnalpha","ratio":-4.0}
    ]);
    assert_eq!(json_ratios(&c, 2), expected);
    assert_eq!(
      json_ratios(&c[1..3], 2),
      json!([
        {"coefficient_index":0,"name":"x","ratio":0.0},
        {"coefficient_index":1,"name":"z","ratio":2.0}
      ])
    );
    assert_eq!(
      json_ratios(&c[..3], 2).as_array().unwrap(),
      &expected.as_array().unwrap()[..3]
    );
  }

  #[test]
  fn unavailable_or_unrepresentable_quotients_stay_null() {
    for (b, se) in [
      (0.0, 0.0),
      (1.0, 0.0),
      (1.0, -1.0),
      (1.0, f64::INFINITY),
      (f64::NAN, 1.0),
      (f64::MAX, 0.5),
      (f64::MIN_POSITIVE, f64::MAX),
    ] {
      let data = json_ratios(&[entry("x", b, se)], 1);
      assert_eq!(data[0].get("ratio"), Some(&Value::Null));
    }
  }
}
