//! The CV grid in the reference application resets NumPy's default_rng(42)
//! for every candidate. Use its initial PCG64 state for this one fixed
//! seed. DML uses a different generator and keeps its own implementation.

struct CvStream {
  state: u128,
  spare: Option<u32>,
}

impl CvStream {
  fn seed_42() -> Self {
    // numpy.random.PCG64(42).state["state"], checked with NumPy 2.4.4.
    Self {
      state: 274_674_114_334_540_486_603_088_602_300_644_985_544,
      spare: None,
    }
  }

  fn word(&mut self) -> u32 {
    if let Some(high) = self.spare.take() {
      return high;
    }
    // PCG XSL-RR 128/64. The shuffle consumes the low half first.
    self.state = self
      .state
      .wrapping_mul(47_026_247_687_942_121_848_144_207_491_837_523_525)
      .wrapping_add(332_724_090_758_049_132_448_979_897_138_935_081_983);
    let value =
      ((self.state as u64) ^ ((self.state >> 64) as u64)).rotate_right((self.state >> 122) as u32);
    self.spare = Some((value >> 32) as u32);
    value as u32
  }

  fn through(&mut self, limit: u32) -> usize {
    let mask = u32::MAX >> limit.leading_zeros();
    loop {
      let next = self.word() & mask;
      if next <= limit {
        return next as usize;
      }
    }
  }
}

pub(crate) fn cv_permutation(n: usize) -> Vec<usize> {
  let mut rows = (0..n).collect::<Vec<_>>();
  let mut stream = CvStream::seed_42();
  for end in (1..n).rev() {
    rows.swap(end, stream.through(end as u32));
  }
  rows
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn seed_42_matches_raw_pcg_and_numpy_permutations() {
    let mut rng = CvStream::seed_42();
    for expected in [
      14276969152011380360_u64,
      8095878257575067585,
      15838336090824644132,
      12864169557245331597,
    ] {
      let word = u64::from(rng.word()) + (u64::from(rng.word()) << 32);
      assert_eq!(word, expected);
    }
    assert_eq!(
      cv_permutation(16),
      [6, 15, 11, 10, 9, 3, 0, 7, 12, 5, 2, 4, 14, 1, 13, 8]
    );
    // Weighted signatures from np.random.default_rng(42).permutation(n)
    for (n, expected) in [
      (4093, 17090185004_u64),
      (4281, 19576710913),
      (100000, 249157033702609),
    ] {
      let rows = cv_permutation(n);
      assert_eq!(
        rows
          .iter()
          .enumerate()
          .map(|(i, r)| (i + 1) as u64 * (*r as u64))
          .sum::<u64>(),
        expected
      );
    }
  }
}
