"""Regression checks for the 2005 illustration register."""

from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

from check_mma_inventory import REGISTER, check_pages, publisher_pages, read_register


class TestMmaInventory(unittest.TestCase):
  def test_register_includes_both_numbering_series_and_appendices(self):
    entries = read_register(REGISTER)
    self.assertEqual(sum(k.startswith("F") for k in entries), 43)
    self.assertEqual(sum(k.startswith("T") for k in entries), 102)
    self.assertTrue({"F3.1", "T3.1", "TA.1", "TB.4"} <= entries.keys())

  def test_missing_or_reassigned_pages_fail(self):
    for pages in [{}, {"F3.1": 51, "T3.1": 50}]:
      with self.assertRaisesRegex(ValueError, "identifiers or page"):
        check_pages(pages)
    with self.assertRaisesRegex(ValueError, "both lists"):
      publisher_pages("List of Figures   page xv\n")
    with self.assertRaisesRegex(ValueError, "duplicate publisher"):
      publisher_pages("  List of Figures\n 3.1 first 50\n 3.1 again 51\n  List of Tables\n")

  def test_malformed_status_duplicate_missing_and_broken_evidence_are_rejected(self):
    row = "| Figure 3.1 | 50 | Context | A diagram. |"
    with TemporaryDirectory() as tmp:
      path = Path(tmp) / "inventory.md"
      for line, message in [
        (row.replace("50", "xx"), "malformed"),
        (row.replace("Context", "Done"), "invalid status"),
        (row + "\n" + row, "duplicate"),
        (row.replace("Context", "Validated"), "needs an evidence"),
        (row.replace("Context", "In progress"), "needs an evidence"),
        (row.replace("A diagram.", "[Diagram](missing.md)"), "broken local link"),
      ]:
        with self.subTest(line=line), self.assertRaisesRegex(ValueError, message):
          path.write_text(line, encoding="utf-8")
          read_register(path)


if __name__ == "__main__":
  unittest.main()
