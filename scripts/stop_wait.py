"""Shared by the Stop hooks (wa-gate, wa-solo gate): the session stops on purpose, never block it.

- waiting(): something it launched in the background (an agent, a Bash command) has not sent its
  task-notification yet: its end wakes the session.
- asking(): its last message waits on the user (AskUserQuestion, or text ending in a question).
"""
import json
import os

TAIL = 8_000_000
LAUNCHED = ("Async agent launched", "running in background", "moved to the background")


def _tail(path):
    try:
        with open(path, "rb") as f:
            f.seek(max(0, os.path.getsize(path) - TAIL))
            return f.read().decode("utf-8", "ignore")
    except (OSError, TypeError):
        return ""


def _entries(text):
    for line in text.splitlines():
        try:
            yield json.loads(line)
        except ValueError:
            continue


def waiting(path):
    text = _tail(path)
    launched = set()
    for line in text.splitlines():
        if not any(m in line for m in LAUNCHED):
            continue
        for entry in _entries(line):
            content = (entry.get("message") or {}).get("content") or []
            if isinstance(content, list):
                launched |= {c.get("tool_use_id") for c in content if isinstance(c, dict)
                             and c.get("type") == "tool_result" and any(m in json.dumps(c.get("content")) for m in LAUNCHED)}
    return any(i and f"<tool-use-id>{i}</tool-use-id>" not in text for i in launched)


def asking(path):
    for entry in reversed(list(_entries(_tail(path)))):
        if entry.get("type") != "assistant":
            continue
        content = (entry.get("message") or {}).get("content") or []
        if not isinstance(content, list):
            continue
        if any(isinstance(c, dict) and c.get("type") == "tool_use" and c.get("name") == "AskUserQuestion" for c in content):
            return True
        text = "\n".join(c.get("text", "") for c in content if isinstance(c, dict) and c.get("type") == "text").strip()
        if text:
            return text.splitlines()[-1].rstrip(" *_`)").endswith("?")
    return False


def on_purpose(path):
    return bool(path) and (waiting(path) or asking(path))
