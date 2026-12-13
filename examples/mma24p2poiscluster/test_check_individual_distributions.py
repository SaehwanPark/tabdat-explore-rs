"""Exercise the real script and reject corrupted distribution artifacts."""
import json
from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest

from check_individual_distributions import audit, FILES

ROOT = Path(__file__).resolve().parents[2]
SOURCE = ROOT/"tests/fixtures/mma24_individual_descriptives/missing"
EXPECTED = ROOT/"tests/fixtures/mma24_individual_distributions"


class DistributionAudit(unittest.TestCase):
  def test_unequal_samples_and_corruption(self):
    with tempfile.TemporaryDirectory() as tmp:
      work = Path(tmp)
      reference = work/"reference"
      shutil.copytree(SOURCE, reference)
      for name in FILES:
        shutil.copyfile(EXPECTED/name, reference/name)
      shutil.copyfile(SOURCE/"input.csv", work/"vietnam_individual.csv")
      script = Path(__file__).with_name("individual_distributions.td").resolve()
      run = subprocess.run([ROOT/"target/debug/tabdat-explore-rs", "--json", "-f", script],
                           cwd=work, capture_output=True, text=True, check=True)
      report = work/"result.jsonl"
      report.write_text(run.stdout)

      def verify():
        return audit(work, reference, SOURCE/"input.csv", "--csv", None)

      self.assertEqual(verify(), ([8, 7, 5], 84, 0))
      for name in FILES:
        with self.subTest(file=name):
          path = work/name
          original = path.read_text()
          path.write_text(original.rsplit(",", 1)[0]+",9876\n")
          with self.assertRaises(AssertionError):
            verify()
          path.write_text(original)
      for kind, path, value in (
        ("SummarizeDetailResult", ("rows", 0, "summary", "maximum"), 7),
        ("SummarizeDetailResult", ("quantile_method",), "type_2"),
        ("TabulateResult", ("rows", 0, 2), 10),
        ("TableResult", ("rows", 0, 2), 7),
        ("PreviewResult", ("rows", 3, 2), 0.25),
        ("ExportResult", ("path",), "other.csv"),
        ("ActivateResult", ("dataset", "row_count"), 7),
      ):
        with self.subTest(kind=kind, path=path):
          records = [json.loads(line) for line in run.stdout.splitlines()]
          targets = [r["data"] for r in records if r["result_type"] == kind]
          target = targets[-1] if kind == "ActivateResult" else targets[0]
          for key in path[:-1]:
            target = target[key]
          target[path[-1]] = value
          report.write_text("\n".join(map(json.dumps, records)))
          with self.assertRaises(AssertionError):
            verify()


if __name__ == "__main__":
  unittest.main()
