"""Read quota windows without printing provider account or credential data."""

import argparse
import json
from pathlib import Path
import shutil
import subprocess

SESSION = 5 * 3600
WEEK = 7 * 24 * 3600


def windows(data, provider, fallback):
  if not fallback:
    matching = [item for item in data if item["provider"] == provider]
    if len(matching) != 1:
      raise ValueError("expected one provider")
    data = matching[0]
  if data["provider"] != provider or data.get("error"):
    raise ValueError("provider error")
  rows = data["windows"] if fallback else data["usage"].values()
  found = {}
  for row in rows:
    if not isinstance(row, dict):
      continue
    if fallback:
      if row.get("usage_known") is not True:
        continue
      duration = row.get("window_seconds")
      value = row.get("remaining_percent")
    else:
      minutes = row.get("windowMinutes")
      if type(minutes) not in (int, float):
        continue
      duration = minutes * 60
      value = row.get("usedPercent")
    if duration not in (SESSION, WEEK):
      continue
    if type(value) not in (int, float) or not 0 <= value <= 100:
      continue
    left = value if fallback else 100 - value
    reset = row.get("resets_at" if fallback else "resetsAt")
    # Multiple model windows of the same length have no unique interpretation.
    found[duration] = None if duration in found else (left, reset)
  return {key: value for key, value in found.items() if value}


def read_usage(provider):
  uvx = shutil.which("uvx") or str(Path.home() / ".local/bin/uvx")
  commands = [
    ["codexbar", "--provider", provider, "--format", "json"],
    [uvx, "--from", "../ai-usage-monitor", "usage", provider, "--json"],
  ]
  result = {}
  for fallback, command in enumerate(commands):
    try:
      output = subprocess.run(command, check=True, capture_output=True, timeout=45)
      current = windows(json.loads(output.stdout), provider, fallback)
    except (OSError, subprocess.SubprocessError, ValueError, KeyError, TypeError,
            AttributeError) as error:
      print(f"{Path(command[0]).name}: {type(error).__name__}")
      continue
    for duration, label in [(SESSION, "5h"), (WEEK, "168h")]:
      if duration in current:
        result.setdefault(duration, current[duration])
      elif duration not in result:
        print(f"{Path(command[0]).name}: no unique valid {label} window")
    if len(result) == 2:
      break
  return result


def decision(result):
  if WEEK in result and result[WEEK][0] < 5:
    return "stop"
  if SESSION in result and result[SESSION][0] < 10:
    return "pause"
  return "continue" if len(result) == 2 else "unknown"


if __name__ == "__main__":
  parser = argparse.ArgumentParser(description=__doc__)
  parser.add_argument("provider", choices=["codex", "antigravity"])
  usage = read_usage(parser.parse_args().provider)
  for duration, (left, reset) in sorted(usage.items()):
    print(f"{duration // 3600}h: {left:g}% left, reset={reset or 'unknown'}")
  print(decision(usage))
