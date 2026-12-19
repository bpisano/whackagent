"""whackagent git helpers: git in a folder, the main checkout a worktree belongs to, the task
a file stem names. Stdlib only, imported from the scripts' own folder.
"""

import re
import subprocess
from pathlib import Path


def git(cwd, *args):
    """Runs git in `cwd`: its trimmed output, none when it fails."""
    proc = subprocess.run(["git", *args], cwd=cwd, capture_output=True, text=True)
    return proc.stdout.strip() if proc.returncode == 0 else None


def main_checkout(cwd):
    """The project a worktree belongs to: events are keyed by it, whatever worktree writes them."""
    common = git(cwd, "rev-parse", "--path-format=absolute", "--git-common-dir")
    return str(Path(common).parent) if common and common.endswith("/.git") else git(cwd, "rev-parse", "--show-toplevel")


def task_key(stem):
    """The task a file stem names, as the TUI keys it: `12-add-login` → 12, `add-login` → its slug."""
    match = re.match(r"(\d+)(?:-|$)", stem)
    return int(match.group(1)) if match else stem
