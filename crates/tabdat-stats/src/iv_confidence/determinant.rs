use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{ToPrimitive, Zero, float::FloatCore};

fn binary_parts(coefficient: f64) -> (i64, i32) {
  if coefficient == 0.0 {
    return (0, 0);
  }
  let (mantissa, exponent, sign) = coefficient.integer_decode();
  let trailing = mantissa.trailing_zeros();
  (
    i64::from(sign) * (mantissa >> trailing) as i64,
    i32::from(exponent) + trailing as i32,
  )
}

/// Evaluate a polynomial determinant with integer arithmetic before rounding
/// its coefficients to f64. Each row is scaled by a power of two so the exact
/// binary values of its input coefficients become integers.
pub(super) fn exact_polynomial_determinant(matrix: &[Vec<Vec<f64>>]) -> Vec<f64> {
  if matrix
    .iter()
    .flatten()
    .flatten()
    .any(|value| !value.is_finite())
  {
    return vec![f64::NAN];
  }
  let mut determinant_exponent = 0;
  let mut degree_bound = 0;
  let mut integer_matrix = Vec::with_capacity(matrix.len());
  for row in matrix {
    let exponent = row
      .iter()
      .flatten()
      .filter(|&&coefficient| coefficient != 0.0)
      .map(|&coefficient| binary_parts(coefficient).1)
      .min();
    let Some(exponent) = exponent else {
      return vec![0.0];
    };
    determinant_exponent += exponent;
    degree_bound += row
      .iter()
      .filter_map(|entry| entry.iter().rposition(|&coefficient| coefficient != 0.0))
      .max()
      .unwrap_or(0);
    integer_matrix.push(
      row
        .iter()
        .map(|entry| {
          entry
            .iter()
            .map(|&coefficient| {
              let (mantissa, power) = binary_parts(coefficient);
              if mantissa == 0 {
                BigInt::ZERO
              } else {
                BigInt::from(mantissa) << (power - exponent) as usize
              }
            })
            .collect::<Vec<_>>()
        })
        .collect::<Vec<_>>(),
    );
  }

  let samples = (0..=degree_bound)
    .map(|point| {
      let evaluated = integer_matrix
        .iter()
        .map(|row| {
          row
            .iter()
            .map(|entry| {
              entry.iter().rev().fold(BigInt::ZERO, |value, coefficient| {
                value * point + coefficient
              })
            })
            .collect::<Vec<_>>()
        })
        .collect();
      integer_determinant(evaluated)
    })
    .collect();
  let denominator = BigInt::from(1) << (-determinant_exponent).max(0) as usize;
  let shift = determinant_exponent.max(0) as usize;
  interpolate_integers(samples)
    .into_iter()
    .map(|coefficient| {
      BigRational::new_raw(coefficient << shift, denominator.clone())
        .to_f64()
        .unwrap_or(f64::NAN)
    })
    .collect()
}

// Bareiss elimination uses the preceding pivot as an exact divisor so all
// intermediate entries stay integers. Row pivoting also handles samples
// where a leading minor vanishes (doi:10.1090/S0025-5718-1968-0226829-0).
fn integer_determinant(mut matrix: Vec<Vec<BigInt>>) -> BigInt {
  let size = matrix.len();
  let mut previous = BigInt::from(1);
  let mut negate = false;
  for column in 0..size.saturating_sub(1) {
    if matrix[column][column].is_zero() {
      let Some(pivot_row) = (column + 1..size).find(|&row| !matrix[row][column].is_zero()) else {
        return BigInt::ZERO;
      };
      matrix.swap(column, pivot_row);
      negate = !negate;
    }
    let (pivot_rows, lower_rows) = matrix.split_at_mut(column + 1);
    let pivot_row = &pivot_rows[column];
    let pivot = &pivot_row[column];
    for row in lower_rows {
      let (eliminated, trailing) = row.split_at_mut(column + 1);
      let multiplier = &eliminated[column];
      for (entry, right) in trailing.iter_mut().zip(&pivot_row[column + 1..]) {
        *entry = (&*entry * pivot - multiplier * right) / &previous;
      }
    }
    previous = pivot.clone();
  }
  let mut last = matrix
    .pop()
    .and_then(|mut row| row.pop())
    .unwrap_or(previous);
  if negate {
    last = -last;
  }
  last
}

// At consecutive integer samples, the coefficient of the monic falling
// factorial of order k is the kth forward difference at zero divided by k!.
// That division is exact for an integer-coefficient polynomial.
fn interpolate_integers(mut samples: Vec<BigInt>) -> Vec<BigInt> {
  let mut newton = Vec::with_capacity(samples.len());
  let mut factorial = BigInt::from(1);
  for order in 0..samples.len() {
    newton.push(&samples[0] / &factorial);
    for index in 0..samples.len() - 1 {
      samples[index] = &samples[index + 1] - &samples[index];
    }
    samples.pop();
    factorial *= order + 1;
  }
  let mut coefficients = Vec::with_capacity(newton.len());
  for (order, coefficient) in newton.into_iter().enumerate().rev() {
    coefficients.push(BigInt::ZERO);
    for index in (1..coefficients.len()).rev() {
      coefficients[index] = &coefficients[index - 1] - &coefficients[index] * order;
    }
    coefficients[0] = coefficient - &coefficients[0] * order;
  }
  coefficients
}

#[cfg(test)]
mod tests {
  use super::exact_polynomial_determinant;

  #[test]
  fn reconstructs_dyadic_coefficients_with_pivoting_and_a_cancelled_leading_term() {
    let matrix = vec![
      vec![vec![0.0], vec![1.0, 0.5], vec![0.5]],
      vec![vec![1.0], vec![0.0, 1.0], vec![0.0]],
      vec![vec![0.0], vec![3.0], vec![-1.0, 0.0, 1.0]],
    ];
    assert_eq!(
      exact_polynomial_determinant(&matrix),
      [2.5, 0.5, -1.0, -0.5, 0.0]
    );
  }
}
