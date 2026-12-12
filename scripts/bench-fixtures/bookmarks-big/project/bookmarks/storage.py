"""Bookmarks on disk, as one JSON file. Knows the file format, nothing about the rules."""

import json
import os
from pathlib import Path

from .domain import Bookmark


def path():
    """Where the bookmarks live: $BOOKMARKS_FILE, default `bookmarks.json` in the current folder."""
    return Path(os.environ.get("BOOKMARKS_FILE", "bookmarks.json"))


def load():
    """Every bookmark, oldest first. No file yet: none."""
    file = path()
    if not file.exists():
        return []
    return [Bookmark(item["url"], item["title"]) for item in json.loads(file.read_text())]


def save(bookmarks):
    """Writes every bookmark back to disk."""
    items = [{"url": b.url, "title": b.title} for b in bookmarks]
    path().write_text(json.dumps(items, indent=2) + "\n")
