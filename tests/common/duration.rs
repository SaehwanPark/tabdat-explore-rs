pub const DESIGN: &str = include_str!("../../examples/mma18p1heterogeneity/duration_source.td");
const DATA: &str = include_str!("../fixtures/duration_exponential/input.csv");

// Broaden the simulated spells to give both mixtures interior maxima.
pub fn data() -> String {
  let mut out = String::new();
  for (i, line) in DATA.lines().enumerate() {
    let mut cells = line
      .split(',')
      .skip(1)
      .map(str::to_owned)
      .collect::<Vec<_>>();
    if i > 0 {
      cells[0] = cells[0].parse::<i64>().unwrap().pow(3).to_string();
    }
    out.push_str(&cells.join(","));
    out.push('\n');
  }
  out
}
