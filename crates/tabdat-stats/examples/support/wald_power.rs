use tabdat_stats::normal_cdf;

pub fn power(critical_z: f64, noncentrality: f64) -> f64 {
  // The noncentral chi-square variate with one df is a shifted normal squared.
  let shift = noncentrality.sqrt();
  normal_cdf(shift - critical_z) + normal_cdf(-shift - critical_z)
}
