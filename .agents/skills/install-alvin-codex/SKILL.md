---
name: install-alvin-codex
description: Safely install or update the latest Alvin custom Codex build from the feat/native-status-dashboard-v147 branch of alvinfu024-dotcom/codex as the user-level `codex` command. Use when a user asks to install the team Codex, replace their current Codex with the native status-dashboard build, enable the three-row footer, or restore the previous user-level Codex after this installation.
---

# Install Alvin Codex

Install the latest HEAD from `feat/native-status-dashboard-v147` as `~/.local/bin/codex`. Record the resolved source commit, and preserve the prior user-level command and Codex configuration before changing either.

## Workflow

1. Inspect without mutation:

   - Run `bash scripts/install.sh --dry-run` after resolving the script relative to this file.
   - Run `uname -s`, `uname -m`, `command -v codex`, and `codex --version` when available.
   - Inspect interactive-shell resolution with `zsh -ic 'whence -v codex'` or `bash -ic 'type codex'`. Record any alias or function that overrides the PATH result.
   - Require macOS or Linux plus `git`, `cargo`, `python3`, and `install`.
   - If a dependency is missing, explain the exact installation and request approval before installing it.
   - Resolve `~/.local/bin/codex` and any existing symlink before asking for approval.

2. Tell the user that installation will:

   - Download and compile the latest public GitHub branch HEAD available when cloning starts.
   - Replace only `~/.local/bin/codex`, never a system or Homebrew binary.
   - Back up an existing user-level command and `~/.codex/config.toml`.
   - Merge the three-row status dashboard configuration.

3. Ask for approval immediately before running the installer because it performs network access, a release build, and user-home writes.

4. Run:

   ```bash
   bash scripts/install.sh
   ```

   Resolve `scripts/install.sh` relative to this `SKILL.md`. Use RTK around the command when available because the Rust build is verbose. If RTK reports failure, read its tee log before diagnosing.

5. Verify:

   ```bash
   "$HOME/.local/bin/codex" --version
   command -v codex
   ```

   The second command must resolve to `~/.local/bin/codex`. If it does not, report the PATH issue and propose the minimal shell-specific PATH change; do not edit a shell startup file without approval.

   Repeat the interactive-shell resolution check. If an alias or function still redirects `codex` elsewhere, report its definition and request approval before changing the relevant shell startup file, even when the redirected binary currently reports the same version.

6. Keep authentication user-owned. Never copy, print, or commit `auth.json`, API keys, sessions, or another user's configuration. Run `codex login` only when the installed command reports that authentication is required.

7. Report the installed version, exact source commit, command path, configuration backup, and executable backup. Tell the user to restart active Codex sessions.

## Restore

When asked to restore, inspect the reported backup path and current target first. Ask for approval, move the current `~/.local/bin/codex` aside with a new timestamp, then move the selected backup back into place. Never guess which backup to restore.
