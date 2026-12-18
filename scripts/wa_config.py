"""whackagent project config, read by the scripts: `.whackagent/config.md` frontmatter and origin.

Stdlib only, imported from the scripts' own folder.
"""

import hashlib
import os
import re
from pathlib import Path

import session_links

CONFIG = Path(".whackagent") / "config.md"


def config_value(text, block, key, default):
    """`<block>.<key>` from config.md's frontmatter: two-level YAML, read by hand (stdlib only)."""
    match = re.search(rf"^{block}:\s*(?:#.*)?\n((?:[ \t]+.*\n|[ \t]*#.*\n|\n)*)", text, re.M)
    found = match and re.search(rf"^[ \t]+{key}:[ \t]*(\"[^\"]*\"|'[^']*'|[^\s#]*)", match.group(1), re.M)
    return found.group(1).strip("\"'") if found else default


def config_text(root):
    """The config of the project `root` belongs to: a worktree without one reads the main checkout's."""
    for folder in (root, session_links.main_checkout(root)):
        path = folder and Path(folder) / CONFIG
        if path and path.exists():
            return path.read_text()
    return None


def on_github(root):
    """`origin` points at github.com: tasks land through PRs, whatever the backend."""
    url = session_links.git(root, "remote", "get-url", "origin") or ""
    return re.search(r"(^|[@/])github\.com[:/]", url) is not None


def worktrees_dir(main):
    """Every whackagent worktree of a project, out of the user's folders: `~/.whackagent/worktrees/
    <repo>-<hash>` (`$WA_HOME` overrides `~/.whackagent`)."""
    real = os.path.realpath(main)
    home = os.environ.get("WA_HOME") or os.path.join(os.path.expanduser("~"), ".whackagent")
    return os.path.join(home, "worktrees", f"{os.path.basename(real)}-{hashlib.sha1(real.encode()).hexdigest()[:6]}")


def old_worktrees_dir(main):
    """Before 2.0: `../.wa-worktrees`, next to the project. Still read while tasks live there."""
    return os.path.join(os.path.dirname(os.path.realpath(main)), ".wa-worktrees")


def task_worktree(main, name):
    """The worktree `name` (task key, `base`): where it already is, else in `worktrees_dir`."""
    old = os.path.join(old_worktrees_dir(main), name)
    return old if os.path.isdir(old) else os.path.join(worktrees_dir(main), name)


def is_wa_worktree(main, path):
    real = os.path.realpath(path)
    return any(os.path.dirname(real) == os.path.realpath(d) for d in (worktrees_dir(main), old_worktrees_dir(main)))
