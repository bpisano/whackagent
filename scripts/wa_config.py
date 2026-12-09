"""whackagent project config, read by the scripts: `.whackagent/config.md` frontmatter and origin.

Stdlib only, imported from the scripts' own folder.
"""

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
