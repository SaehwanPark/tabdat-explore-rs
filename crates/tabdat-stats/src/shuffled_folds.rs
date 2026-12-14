//! Seeded shuffled folds compatible with the original NumPy RandomState
//! permutation. The order within each training and test set stays stable.
//! This stream is separate from the paired bootstrap stream.
struct Mt19937 {
  state: [u32; 624],
  index: usize,
}

impl Mt19937 {
  fn new(seed: u32) -> Self {
    let mut state = [0; 624];
    state[0] = seed;
    for i in 1..624 {
      let old = state[i - 1];
      state[i] = 1_812_433_253u32
        .wrapping_mul(old ^ (old >> 30))
        .wrapping_add(i as u32);
    }
    Self { state, index: 624 }
  }

  fn next(&mut self) -> u32 {
    if self.index == 624 {
      for i in 0..624 {
        let pair = (self.state[i] & 0x80000000) | (self.state[(i + 1) % 624] & 0x7fffffff);
        self.state[i] =
          self.state[(i + 397) % 624] ^ (pair >> 1) ^ if pair & 1 == 1 { 0x9908b0df } else { 0 };
      }
      self.index = 0;
    }
    let mut value = self.state[self.index];
    self.index += 1;
    value ^= value >> 11;
    value ^= (value << 7) & 0x9d2c5680;
    value ^= (value << 15) & 0xefc60000;
    value ^ (value >> 18)
  }

  fn through(&mut self, max: u32) -> usize {
    let mask = u32::MAX >> max.leading_zeros();
    loop {
      let value = self.next() & mask;
      if value <= max {
        return value as usize;
      }
    }
  }
}

/// One-based validation fold membership, aligned to complete observations.
/// The caller supplies 2 <= k <= n <= 100000.
pub(crate) fn shuffled_folds(n: usize, k: usize, seed: u32) -> Vec<usize> {
  let mut index = (0..n).collect::<Vec<_>>();
  let mut rng = Mt19937::new(seed);
  for end in (1..n).rev() {
    index.swap(end, rng.through(end as u32));
  }
  let mut fold = vec![0; n];
  let mut start = 0;
  for j in 0..k {
    let end = start + n / k + usize::from(j < n % k);
    for &i in &index[start..end] {
      fold[i] = j + 1;
    }
    start = end;
  }
  fold
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn shuffled_folds_agree_with_numpy_including_multiple_state_updates() {
    // NumPy 2.4 RandomState(42).permutation(12) starts 10,9,0,8,5,2.
    assert_eq!(
      shuffled_folds(12, 3, 42),
      [1, 2, 2, 3, 3, 2, 3, 3, 1, 1, 1, 2]
    );
    let f = shuffled_folds(4093, 7, 2025);
    let checksum = f
      .iter()
      .enumerate()
      .map(|(i, &v)| (i + 1) as u64 * v as u64)
      .sum::<u64>();
    assert_eq!(checksum, 33672898);
  }
}
