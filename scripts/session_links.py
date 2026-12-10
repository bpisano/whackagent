"""whackagent session links: which Claude session holds which task, read by the TUI.

Rows live in ~/.cache/whackagent/links.json ($WA_LINKS_FILE in tests). Written by the board
scripts on claim / release / create, by scripts/board-hook (agent id, /clear) and by the TUI (`open`
rows), never by the model. Stdlib only, imported from the scripts' own folder.
"""

import fcntl
import json
import os
import subprocess
import time
from pathlib import Path

LINKS_KEPT = 500
SESSION_VAR = "CLAUDE_CODE_SESSION_ID"


def links_path():
    """Read at each call: tests move $HOME and $WA_LINKS_FILE after import."""
    return Path(os.environ.get("WA_LINKS_FILE") or Path.home() / ".cache" / "whackagent" / "links.json")


def git(cwd, *args):
    """Runs git in `cwd`: its trimmed output, none when it fails."""
    proc = subprocess.run(["git", *args], cwd=cwd, capture_output=True, text=True)
    return proc.stdout.strip() if proc.returncode == 0 else None


def main_checkout(cwd):
    """The project a worktree belongs to: links are keyed by it, whatever worktree claims."""
    common = git(cwd, "rev-parse", "--path-format=absolute", "--git-common-dir")
    return str(Path(common).parent) if common and common.endswith("/.git") else git(cwd, "rev-parse", "--show-toplevel")


def edit_links(change):
    """Read-change-write links.json under a lock: autopilot workers claim side by side."""
    path = links_path()
    path.parent.mkdir(parents=True, exist_ok=True)
    with open(path.with_name(path.name + ".lock"), "w") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        try:
            data = json.loads(path.read_text())
        except (OSError, ValueError):
            data = {}
        data.setdefault("links", [])
        data.setdefault("clears", {})
        change(data)
        data["links"] = data["links"][-LINKS_KEPT:]
        draft = path.with_name(path.name + ".tmp")
        draft.write_text(json.dumps(data, indent=1))
        os.replace(draft, path)


def record(task, phase, event):
    """Links the calling Claude session to a claim, release or create. Outside Claude, nothing.

    Returns the error text when the link could not be written: the board write already
    succeeded, the caller only reports it.
    """
    session = os.environ.get(SESSION_VAR)
    if not session:
        return None
    cwd = os.getcwd()
    try:
        project = main_checkout(cwd)
        if not project:
            return None
        row = {
            "project": project,
            "task": task,
            "session_id": session,
            "agent_id": None,
            "phase": phase,
            "event": event,
            "cwd": cwd,
            "at": int(time.time()),
        }
        edit_links(lambda data: data["links"].append(row))
    except (OSError, ValueError) as error:
        return f"session link not written: {error}"
    return None
