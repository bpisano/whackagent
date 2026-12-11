"""whackagent session links: which Claude session holds which task, read by the TUI.

Rows live in ~/.cache/whackagent/links.json ($WA_LINKS_FILE in tests). Written by the board
scripts on claim / release / create (a claim with the state it moved the card from and to), by
scripts/board-hook (agent id, /clear, `state` rows with the task state a session left and set,
`touch` rows for a task file it edited without moving it) and by the TUI (`open` rows), never by
the model. Stdlib only, imported from the scripts' own folder.
"""

import fcntl
import json
import os
import re
import subprocess
import time
from pathlib import Path

LINKS_KEPT = 500
SESSION_VAR = "CLAUDE_CODE_SESSION_ID"
GRILL_STATES = {None, "draft", "grilling"}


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


def task_key(stem):
    """The task a file stem names, as the TUI keys it: `12-add-login` → 12, `add-login` → its slug."""
    match = re.match(r"(\d+)(?:-|$)", stem)
    return int(match.group(1)) if match else stem


def link_row(project, task, session, phase, event, cwd, agent=None):
    """One links.json row, stamped now."""
    return {
        "project": project,
        "task": task,
        "session_id": session,
        "agent_id": agent,
        "phase": phase,
        "event": event,
        "cwd": cwd,
        "at": int(time.time()),
    }


def record(task, phase, event, moved=None):
    """Links the calling Claude session to a claim, release or create. Outside Claude, nothing.
    `moved` holds `(before, after)` when it moved the task: a claim moves its card.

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
        row = link_row(project, task, session, phase, event, cwd)
        if moved:
            row["from"], row["to"] = moved
        edit_links(lambda data: data["links"].append(row))
    except (OSError, ValueError) as error:
        return f"session link not written: {error}"
    return None


def phase_of(state):
    """The step a task in `state` is at: none for a new task."""
    return "grilling" if state in GRILL_STATES else "coding"


def record_states(session, agent, cwd, changes, checkout=None):
    """Links `session`, run in `cwd`, to the states it gave tasks of the project `checkout` (else
    `cwd`) belongs to: `changes` holds `(task, before, after)`, `before` none for a new task. The
    phase is the step the change belongs to."""
    project = main_checkout(checkout or cwd)
    if not session or not project or not changes:
        return
    rows = [
        {
            **link_row(project, task, session, phase_of(before), "state", cwd, agent),
            "from": before,
            "to": after,
        }
        for task, before, after in changes
    ]
    edit_links(lambda data: data["links"].extend(rows))


def record_touch(session, agent, cwd, task, state, checkout=None):
    """Links `session` to a task of the project `checkout` (else `cwd`) belongs to that it touched
    without moving it from `state`. Once per session and task: its other rows already show it."""
    project = main_checkout(checkout or cwd)
    if not session or not project:
        return

    def touch(data):
        if not any(r["session_id"] == session and r["project"] == project and r["task"] == task for r in data["links"]):
            data["links"].append(link_row(project, task, session, phase_of(state), "touch", cwd, agent))

    edit_links(touch)
