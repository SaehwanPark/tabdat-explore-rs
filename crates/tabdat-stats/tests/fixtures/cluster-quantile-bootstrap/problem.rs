use tabdat_stats::{EstimationProblem, EstimationSample};

pub fn problem() -> EstimationProblem {
  let mut retained = Vec::new();
  let mut response = Vec::new();
  let mut design = Vec::new();
  let mut groups = Vec::new();
  for line in include_str!("inputs.csv").lines().skip(1) {
    let fields = line.split(',').collect::<Vec<_>>();
    if fields[1..].contains(&"") {
      continue;
    }
    retained.push(fields[0].parse::<usize>().unwrap() - 1);
    response.push(fields[1].parse().unwrap());
    design.push(vec![fields[2].parse().unwrap(), fields[3].parse().unwrap()]);
    groups.push(fields[4].to_owned());
  }
  let n = response.len();
  EstimationProblem::new("y", vec!["x".into(), "z".into()], response, design)
    .unwrap()
    .with_sample(EstimationSample::new(retained, n + 3, 3, None, Some(groups)).unwrap())
}
