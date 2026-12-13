import subprocess
import sys
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parent.parent


@pytest.fixture
def bookmarks(tmp_path, monkeypatch):
    """Runs the CLI on a bookmarks file of its own; returns stdout."""
    monkeypatch.setenv("BOOKMARKS_FILE", str(tmp_path / "bookmarks.json"))

    def run(*args, ok=True):
        result = subprocess.run([sys.executable, "-m", "bookmarks", *args], cwd=ROOT, capture_output=True, text=True)
        assert (result.returncode == 0) == ok, result.stderr
        return result.stdout

    return run


def test_list_is_empty_at_first(bookmarks):
    assert bookmarks("list") == ""


def test_add_then_list(bookmarks):
    bookmarks("add", "https://python.org", "Python")
    bookmarks("add", "https://pytest.org", "Pytest")
    assert bookmarks("list").splitlines() == ["1. Python <https://python.org>", "2. Pytest <https://pytest.org>"]


def test_bad_url_is_refused(bookmarks):
    bookmarks("add", "python.org", "Python", ok=False)
    assert bookmarks("list") == ""


def test_search_keeps_numbers(bookmarks):
    bookmarks("add", "https://python.org", "Python")
    bookmarks("add", "https://pytest.org", "Pytest")
    assert bookmarks("search", "PYTEST").splitlines() == ["2. Pytest <https://pytest.org>"]


def test_remove_moves_later_ones_up(bookmarks):
    bookmarks("add", "https://python.org", "Python")
    bookmarks("add", "https://pytest.org", "Pytest")
    bookmarks("remove", "1")
    assert bookmarks("list").splitlines() == ["1. Pytest <https://pytest.org>"]


def test_remove_unknown_fails(bookmarks):
    bookmarks("remove", "3", ok=False)
