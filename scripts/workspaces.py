"""whackagent workspace journal: the append-only truth for workspaces, folded by the TUI.

~/.cache/whackagent/workspaces.jsonl ($WA_WORKSPACES_FILE in tests), one JSON event per line.
Written by the board scripts, scripts/board-hook and the TUI, never by the model. Stdlib only,
imported from the scripts' own folder.
"""

import fcntl
import json
import os
import time
from pathlib import Path

import git_tools

WORKSPACE_VAR = "WA_WORKSPACE"
JOB_ID_LENGTH = 8  # as in the TUI: a job is named by the start of its session id


def journal_path():
    """Read at each call: tests move $HOME and $WA_WORKSPACES_FILE after import."""
    return Path(os.environ.get("WA_WORKSPACES_FILE") or Path.home() / ".cache" / "whackagent" / "workspaces.jsonl")


def append(event):
    """One line per call, stamped `at`, under a flock so two writers never interleave.
    Raises OSError when the file can't be written."""
    path = journal_path()
    path.parent.mkdir(parents=True, exist_ok=True)
    stamped = {**event, "at": event.get("at", int(time.time()))}
    line = json.dumps(stamped, ensure_ascii=False, separators=(",", ":")) + "\n"
    with open(path, "a", encoding="utf-8") as journal:
        fcntl.flock(journal, fcntl.LOCK_EX)
        journal.write(line)
        journal.flush()


def record(event, task, phase=None, before=None, after=None, checkout=None):
    """Journals a task event of the project `checkout` (else the current folder) belongs to, in
    a Claude session or not. `ws` is $WA_WORKSPACE, left out outside any workspace.

    Returns the error text when the line could not be written: the board write already
    succeeded, the caller only reports it.
    """
    row = {"event": event, "task": task}
    row.update({key: value for key, value in (("phase", phase), ("from", before), ("to", after)) if value is not None})
    if os.environ.get(WORKSPACE_VAR):
        row["ws"] = os.environ[WORKSPACE_VAR]
    try:
        project = git_tools.main_checkout(checkout or os.getcwd())
        if project:
            row["project"] = project
        append(row)
    except (OSError, ValueError) as error:
        return f"workspace journal not written: {error}"
    return None


def follow(session):
    """`/clear` gave the conversation of $WA_WORKSPACE the new id `session`: its job is the
    workspace's too. Nothing outside any workspace. Raises OSError when the file can't be written."""
    if session and os.environ.get(WORKSPACE_VAR):
        append({"event": "job", "ws": os.environ[WORKSPACE_VAR], "job": session[:JOB_ID_LENGTH]})
