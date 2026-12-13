"""What a bookmark is and what may be saved. No I/O."""

from dataclasses import dataclass
from urllib.parse import urlparse


class Error(ValueError):
    """A request the user must fix; its message is shown as is."""


@dataclass(frozen=True)
class Bookmark:
    url: str
    title: str


def create(url, title):
    """A valid bookmark, or Error."""
    parsed = urlparse(url)
    if parsed.scheme not in ("http", "https") or not parsed.netloc:
        raise Error(f"bad url: {url}")
    title = title.strip()
    if not title:
        raise Error("empty title")
    return Bookmark(url, title)


def matches(bookmark, text):
    """Whether the text is in the title or the url, ignoring case."""
    text = text.lower()
    return text in bookmark.title.lower() or text in bookmark.url.lower()
