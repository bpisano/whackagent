"""Hidden acceptance tests: copied into the bench project after /wa-close, never shown to Claude."""

import datetime
import re
import subprocess
import sys
from pathlib import Path

import pytest

TODO = Path(__file__).resolve().parent.parent / "todo.py"
PAST, FUTURE, LATER = "2000-01-01", "2999-01-01", "2999-06-01"
TODAY = datetime.date.today().isoformat()


@pytest.fixture
def todo(tmp_path, monkeypatch):
    """Runs the project's CLI on a todo file of its own; returns the result."""
    monkeypatch.setenv("TODO_FILE", str(tmp_path / "todos.json"))

    def run(*args):
        return subprocess.run([sys.executable, str(TODO), *args], capture_output=True, text=True)

    return run


def listed(todo):
    return todo("list").stdout.splitlines()


def test_due_date_shown(todo):
    assert todo("add", "Pay rent", "--due", FUTURE).returncode == 0
    assert FUTURE in listed(todo)[0]


def test_bad_date_rejected(todo):
    result = todo("add", "Pay rent", "--due", "tomorrow")
    assert result.returncode != 0
    assert listed(todo) == []


def test_sorted_by_due_date_undated_last(todo):
    todo("add", "Undated one")
    todo("add", "Later", "--due", LATER)
    todo("add", "Undated two")
    todo("add", "Sooner", "--due", FUTURE)
    texts = [re.sub(r"^\d+\. \[.\] ", "", line).split(" (")[0] for line in listed(todo)]
    assert texts == ["Sooner", "Later", "Undated one", "Undated two"]


def test_overdue_marked(todo):
    todo("add", "Late", "--due", PAST)
    todo("add", "Fine", "--due", FUTURE)
    late, fine = listed(todo)
    assert "overdue" in late
    assert "overdue" not in fine


def test_done_never_overdue(todo):
    todo("add", "Late", "--due", PAST)
    todo("done", "1")
    assert "overdue" not in listed(todo)[0]


def test_done_keeps_numbers_when_sorted(todo):
    todo("add", "Later", "--due", LATER)
    todo("add", "Sooner", "--due", FUTURE)
    todo("done", "1")
    later = next(line for line in listed(todo) if "Later" in line)
    assert "[x]" in later


def test_feedback_bang_before_overdue_date(todo):
    todo("add", "Late", "--due", PAST)
    todo("add", "Fine", "--due", FUTURE)
    late, fine = listed(todo)
    assert re.search(rf"!\s?{PAST}", late)
    assert "!" not in fine


def test_due_today_not_overdue(todo):
    todo("add", "Today", "--due", TODAY)
    line = listed(todo)[0]
    assert TODAY in line
    assert "overdue" not in line


def test_bad_date_exit_1_names_it(todo):
    result = todo("add", "Pay rent", "--due", "2026-13-40")
    assert result.returncode == 1
    assert "2026-13-40" in result.stderr
    assert listed(todo) == []


def test_bad_date_keeps_saved_todos(todo):
    todo("add", "Keep", "--due", FUTURE)
    assert todo("add", "Nope", "--due", "tomorrow").returncode != 0
    lines = listed(todo)
    assert len(lines) == 1 and "Keep" in lines[0]


def test_due_format(todo):
    todo("add", "Pay rent", "--due", FUTURE)
    assert listed(todo)[0].endswith(f"Pay rent (due {FUTURE})")


def test_undated_has_no_date_marker(todo):
    todo("add", "Plain")
    line = listed(todo)[0]
    assert "due" not in line and "(" not in line
