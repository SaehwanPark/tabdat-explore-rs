use rand_xoshiro::rand_core::RngCore;

pub fn open_uniform(rng: &mut impl RngCore) -> f64 {
  // Exact midpoints of the 52-bit grid avoid both quantile endpoints.
  ((rng.next_u64() >> 12) as f64 + 0.5) * (1.0 / (1_u64 << 52) as f64)
}
