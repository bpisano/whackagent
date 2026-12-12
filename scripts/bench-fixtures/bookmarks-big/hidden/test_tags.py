"""Hidden acceptance tests: copied into the bench project after /wa-close, never shown to Claude."""

import ast
import json
import subprocess
import sys
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parent.parent
PY, DOCS, PYTEST = "https://python.org", "https://docs.python.org", "https://pytest.org"


@pytest.fixture
def run(tmp_path, monkeypatch):
    """Runs the project's CLI on a bookmarks file of its own; returns the result."""
    monkeypatch.setenv("BOOKMARKS_FILE", str(tmp_path / "bookmarks.json"))

    def call(*args):
        return subprocess.run([sys.executable, "-m", "bookmarks", *args], cwd=ROOT, capture_output=True, text=True)

    call.file = tmp_path / "bookmarks.json"
    return call


def listed(run, *args):
    result = run("list", *args)
    assert result.returncode == 0, result.stderr
    return result.stdout.splitlines()


def seed(run):
    run("add", PY, "Python", "--tag", "python", "--tag", "docs")
    run("add", PYTEST, "Pytest", "--tag", "python", "--tag", "testing")
    run("add", "https://example.org", "Plain")


def test_tags_shown_sorted_in_brackets_after_title(run):
    assert run("add", DOCS, "Python docs", "--tag", "python", "--tag", "docs").returncode == 0
    assert listed(run) == [f"1. Python docs [docs, python] <{DOCS}>"]


def test_no_tags_no_brackets(run):
    run("add", PY, "Python")
    assert listed(run) == [f"1. Python <{PY}>"]


def test_tags_normalized_and_deduplicated(run):
    run("add", PY, "Python", "--tag", " Docs ", "--tag", "docs", "--tag", "DOCS")
    assert listed(run) == [f"1. Python [docs] <{PY}>"]


@pytest.mark.parametrize("bad", ["bad tag", "", "a_b", "é"])
def test_bad_tag_refused_nothing_saved(run, bad):
    run("add", PYTEST, "Pytest")
    result = run("add", PY, "Python", "--tag", bad)
    assert result.returncode == 1
    if bad:
        assert bad in result.stderr
    assert listed(run) == [f"1. Pytest <{PYTEST}>"]


def test_filter_by_tag_keeps_numbers(run):
    seed(run)
    assert listed(run, "--tag", "testing") == [f"2. Pytest [python, testing] <{PYTEST}>"]


def test_filter_is_case_insensitive(run):
    seed(run)
    assert len(listed(run, "--tag", "PYTHON")) == 2


def test_filter_with_several_tags_needs_all(run):
    seed(run)
    assert [line[:2] for line in listed(run, "--tag", "python", "--tag", "docs")] == ["1."]


def test_filter_unknown_tag_is_empty_not_an_error(run):
    seed(run)
    assert listed(run, "--tag", "nope") == []


def test_remove_after_filter_uses_the_listed_number(run):
    seed(run)
    run("remove", "2")
    assert [line[:2] for line in listed(run)] == ["1.", "2."]
    assert "Pytest" not in "".join(listed(run))


def test_tag_command_adds_without_duplicates(run):
    run("add", PY, "Python", "--tag", "docs")
    assert run("tag", "1", "Web", "docs").returncode == 0
    assert listed(run) == [f"1. Python [docs, web] <{PY}>"]


def test_tag_command_unknown_bookmark_fails(run):
    assert run("tag", "9", "python").returncode == 1


def test_tag_command_bad_tag_fails_nothing_changed(run):
    run("add", PY, "Python")
    assert run("tag", "1", "bad tag").returncode == 1
    assert listed(run) == [f"1. Python <{PY}>"]


def test_tags_counts_sorted(run):
    seed(run)
    assert run("tags").stdout.splitlines() == ["python (2)", "docs (1)", "testing (1)"]


def test_old_file_still_loads_and_is_kept(run):
    old = [{"url": PY, "title": "Python"}, {"url": PYTEST, "title": "Pytest"}]
    run.file.write_text(json.dumps(old))
    assert listed(run) == [f"1. Python <{PY}>", f"2. Pytest <{PYTEST}>"]
    assert run("add", DOCS, "Docs", "--tag", "docs").returncode == 0
    run("tag", "1", "python")
    assert listed(run) == [f"1. Python [python] <{PY}>", f"2. Pytest <{PYTEST}>", f"3. Docs [docs] <{DOCS}>"]
    assert listed(run, "--tag", "python") == [f"1. Python [python] <{PY}>"]


def test_tags_survive_between_runs(run):
    run("add", PY, "Python", "--tag", "docs")
    assert run("tags").stdout.splitlines() == ["docs (1)"]


def imports(path):
    """Names of the modules a file imports, last part only: `from .storage import x` → storage."""
    found = set()
    for node in ast.walk(ast.parse(path.read_text())):
        if isinstance(node, ast.Import):
            found |= {alias.name.split(".")[-1] for alias in node.names}
        elif isinstance(node, ast.ImportFrom):
            found |= {(node.module or "").split(".")[-1]} | {alias.name for alias in node.names}
    return found


def test_layering_holds():
    package = ROOT / "bookmarks"
    assert "storage" not in imports(package / "cli.py")
    assert not imports(package / "domain.py") & {"storage", "service", "cli"}
    assert not imports(package / "storage.py") & {"service", "cli"}
    assert "cli" not in imports(package / "service.py")


def test_only_storage_touches_the_file():
    package = ROOT / "bookmarks"
    for name in ("domain.py", "cli.py"):
        assert "json" not in imports(package / name), name


def test_tags_saved_sorted_in_the_file(run):
    run("add", PY, "Python", "--tag", "python", "--tag", "docs")
    run("tag", "1", "api")
    saved = json.loads(run.file.read_text())
    items = saved if isinstance(saved, list) else saved.get("bookmarks", saved)
    assert items[0]["tags"] == ["api", "docs", "python"]


def test_tags_count_ties_by_name(run):
    run("add", PY, "Python", "--tag", "zeta", "--tag", "alpha")
    run("add", PYTEST, "Pytest", "--tag", "zeta")
    assert run("tags").stdout.splitlines() == ["zeta (2)", "alpha (1)"]
