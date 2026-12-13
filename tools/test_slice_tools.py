import contextlib
import io
import json
import subprocess
import unittest
from unittest.mock import patch

from doc_section import section
from slice_usage import SESSION, WEEK, decision, read_usage, windows


class UsageTests(unittest.TestCase):
  def test_boundaries_and_precedence(self):
    for week, session, expected in [
      (5, 10, "continue"), (4.99, 9, "stop"), (5, 9.99, "pause"),
    ]:
      self.assertEqual(decision({WEEK: (week, None), SESSION: (session, None)}), expected)
    self.assertEqual(decision({WEEK: (90, None)}), "unknown")
    self.assertEqual(decision({SESSION: (0, None)}), "pause")

  def test_duration_overrides_session_label(self):
    data = {"provider": "codex", "windows": [
      dict(id="session", window_seconds=WEEK, remaining_percent=90, usage_known=True),
      dict(window_seconds=SESSION, remaining_percent=0, usage_known=False),
    ]}
    self.assertEqual(windows(data, "codex", True), {WEEK: (90, None)})

  def test_ambiguous_and_invalid_windows(self):
    row = dict(windowMinutes=300, usedPercent=99)
    usage = dict(primary=row, secondary=row, extra=dict(windowMinutes=10080, usedPercent=-1))
    self.assertEqual(windows([dict(provider="codex", usage=usage)], "codex", False), {})

  @patch("slice_usage.subprocess.run")
  def test_fallback_only_fills_gaps(self, run):
    first = [dict(provider="codex", usage=dict(primary=dict(windowMinutes=300, usedPercent=91)))]
    second = dict(provider="codex", windows=[
      dict(window_seconds=duration, remaining_percent=80, usage_known=True)
      for duration in [SESSION, WEEK]
    ])
    run.side_effect = [subprocess.CompletedProcess([], 0, json.dumps(data))
                       for data in (first, second)]
    with contextlib.redirect_stdout(io.StringIO()):
      self.assertEqual(read_usage("codex"), {SESSION: (9, None), WEEK: (80, None)})

  @patch("slice_usage.subprocess.run")
  def test_outage_without_raw_output(self, run):
    run.side_effect = [FileNotFoundError(), subprocess.CompletedProcess([], 0, "private")]
    with contextlib.redirect_stdout(io.StringIO()) as output:
      self.assertEqual(decision(read_usage("codex")), "unknown")
    self.assertNotIn("private", output.getvalue())


class SectionTests(unittest.TestCase):
  def test_exact_heading_includes_children_and_fenced_examples(self):
    body = "## A.1\n### child\n~~~sh\n# comment\n~~~~\n"
    lines = ("# Parent\n" + body + "## A.10\n").splitlines(True)
    self.assertEqual(section(lines, "a.1"), body)
    self.assertEqual(section(lines, "A.10"), "## A.10\n")

  def test_missing_or_ambiguous_never_selects_first(self):
    with contextlib.redirect_stderr(io.StringIO()) as output:
      for query in ["A", "absent"]:
        with self.assertRaises(SystemExit):
          section(["## A1\n", "## A2\n"], query)
    self.assertEqual(output.getvalue(), "1: A1\n2: A2\n")
