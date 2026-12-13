import contextlib
import io
import json
import subprocess
import unittest
from unittest.mock import patch

from doc_section import section
from slice_usage import SESSION, WEEK, decision, read_usage, windows


class UsageTests(unittest.TestCase):
  def test_codex_only_requires_weekly_usage(self):
    self.assertEqual(decision({WEEK: (5, None)}), "continue")
    self.assertEqual(decision({WEEK: (4.99, None)}), "stop")
    self.assertEqual(decision({WEEK: (90, None), SESSION: (0, None)}), "continue")
    self.assertEqual(decision({SESSION: (0, None)}), "unknown")

  @patch("slice_usage.subprocess.run")
  def test_codex_never_queries_fallback_for_a_session(self, run):
    for extra in [{}, {"short": dict(windowMinutes=300, usedPercent=100)}]:
      usage = dict(primary=dict(windowMinutes=10080, usedPercent=20), **extra)
      run.return_value = subprocess.CompletedProcess([], 0, json.dumps([
        dict(provider="codex", usage=usage)
      ]))
      with contextlib.redirect_stdout(io.StringIO()) as output:
        self.assertEqual(read_usage("codex"), {WEEK: (80, None)})
      self.assertEqual(output.getvalue(), "")
      run.assert_called_once()
      run.reset_mock()

  def test_antigravity_boundaries_and_precedence(self):
    for week, session, expected in [
      (5, 10, "continue"), (4.99, 9, "stop"), (5, 9.99, "pause"),
    ]:
      self.assertEqual(decision({WEEK: (week, None), SESSION: (session, None)}, "antigravity"), expected)
    self.assertEqual(decision({WEEK: (90, None)}, "antigravity"), "unknown")
    self.assertEqual(decision({SESSION: (0, None)}, "antigravity"), "pause")

  def test_duration_overrides_session_label(self):
    data = {"provider": "codex", "windows": [
      dict(id="session", window_seconds=WEEK, remaining_percent=90, usage_known=True),
      dict(window_seconds=SESSION, remaining_percent=0, usage_known=True),
    ]}
    self.assertEqual(windows(data, "codex", True), {WEEK: (90, None)})

  def test_ambiguous_and_invalid_windows(self):
    row = dict(windowMinutes=10080, usedPercent=99)
    usage = dict(primary=row, secondary=row, extra=dict(windowMinutes=10080, usedPercent=-1))
    self.assertEqual(windows([dict(provider="codex", usage=usage)], "codex", False), {})

  @patch("slice_usage.subprocess.run")
  def test_codex_fallback_only_reads_weekly_usage(self, run):
    first = [dict(provider="codex", usage=dict(primary=dict(windowMinutes=300, usedPercent=91)))]
    second = dict(provider="codex", windows=[
      dict(window_seconds=duration, remaining_percent=80, usage_known=True)
      for duration in [SESSION, WEEK]
    ])
    run.side_effect = [subprocess.CompletedProcess([], 0, json.dumps(data))
                       for data in (first, second)]
    with contextlib.redirect_stdout(io.StringIO()) as output:
      self.assertEqual(read_usage("codex"), {WEEK: (80, None)})
    self.assertEqual(run.call_count, 2)
    self.assertNotIn("5h", output.getvalue())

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
