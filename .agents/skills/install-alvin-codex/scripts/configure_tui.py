#!/usr/bin/env python3
"""Merge the Alvin Codex dashboard settings into the user's config safely."""

from __future__ import annotations

import re
import shutil
import sys
from datetime import datetime
from pathlib import Path


STATUS_LINE = (
    'status_line = ["model-with-reasoning", "current-dir", "context-used", '
    '"context-remaining", "context-window-size", "five-hour-limit", '
    '"weekly-limit", "used-tokens", "total-input-tokens", '
    '"total-output-tokens"]'
)
USE_COLORS = "status_line_use_colors = true"


def unique_backup_path(config_path: Path) -> Path:
    """Return a non-existing timestamped backup path beside the config file."""
    timestamp = datetime.now().strftime("%Y%m%d-%H%M%S")
    candidate = config_path.with_name(f"{config_path.name}.backup-{timestamp}")
    suffix = 1
    while candidate.exists():
        candidate = config_path.with_name(
            f"{config_path.name}.backup-{timestamp}.{suffix}"
        )
        suffix += 1
    return candidate


def merge_tui_settings(text: str) -> str:
    """Replace only dashboard keys in the first TUI section or append one."""
    section_match = re.search(r"(?m)^\[tui\]\s*$", text)
    if not section_match:
        prefix = f"{text.rstrip()}\n\n" if text.strip() else ""
        return f"{prefix}[tui]\n{STATUS_LINE}\n{USE_COLORS}\n"

    section_start = section_match.end()
    next_section = re.search(r"(?m)^\[[^\n]+\]\s*$", text[section_start:])
    section_end = (
        section_start + next_section.start() if next_section else len(text)
    )
    section = text[section_start:section_end]
    section = re.sub(
        r"(?ms)^\s*status_line\s*=\s*\[.*?\]\s*(?:\n|$)", "", section
    )
    section = re.sub(
        r"(?m)^\s*status_line_use_colors\s*=.*(?:\n|$)", "", section
    )
    replacement = f"\n{STATUS_LINE}\n{USE_COLORS}\n{section.lstrip()}"
    return f"{text[:section_start]}{replacement}{text[section_end:]}"


def main() -> int:
    """Back up the config, merge dashboard settings, and print the backup path."""
    if len(sys.argv) != 2:
        print("usage: configure_tui.py CONFIG_PATH", file=sys.stderr)
        return 2

    config_path = Path(sys.argv[1]).expanduser()
    config_path.parent.mkdir(parents=True, exist_ok=True)
    original = config_path.read_text(encoding="utf-8") if config_path.exists() else ""
    backup_path = unique_backup_path(config_path)
    if config_path.exists():
        shutil.copy2(config_path, backup_path)

    temporary_path = config_path.with_name(f".{config_path.name}.tmp")
    temporary_path.write_text(merge_tui_settings(original), encoding="utf-8")
    if config_path.exists():
        shutil.copymode(config_path, temporary_path)
    temporary_path.replace(config_path)
    print(backup_path if backup_path.exists() else "none")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
