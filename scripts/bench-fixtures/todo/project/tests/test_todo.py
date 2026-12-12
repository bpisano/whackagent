import subprocess
import sys
from pathlib import Path

import pytest

TODO = Path(__file__).resolve().parent.parent / "todo.py"


@pytest.fixture
def todo(tmp_path, monkeypatch):
    """Runs the CLI on a todo file of its own; returns stdout."""
    monkeypatch.setenv("TODO_FILE", str(tmp_path / "todos.json"))

    def run(*args, ok=True):
        result = subprocess.run([sys.executable, str(TODO), *args], capture_output=True, text=True)
        assert (result.returncode == 0) == ok, result.stderr
        return result.stdout

    return run


def test_list_is_empty_at_first(todo):
    assert todo("list") == ""


def test_add_then_list(todo):
    todo("add", "Buy milk")
    todo("add", "Call mum")
    assert todo("list").splitlines() == ["1. [ ] Buy milk", "2. [ ] Call mum"]


def test_done_marks_the_todo(todo):
    todo("add", "Buy milk")
    todo("done", "1")
    assert todo("list").splitlines() == ["1. [x] Buy milk"]


def test_done_on_unknown_todo_fails(todo):
    todo("done", "3", ok=False)
