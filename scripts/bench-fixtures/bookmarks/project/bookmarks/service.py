"""The things a user can do with bookmarks. Glues the rules (domain) to the disk (storage)."""

from . import domain, storage
from .domain import Error


def add(url, title):
    """Saves a new bookmark; its number."""
    bookmarks = storage.load()
    bookmarks.append(domain.create(url, title))
    storage.save(bookmarks)
    return len(bookmarks)


def numbered():
    """Every bookmark with its number (order added, from 1)."""
    return list(enumerate(storage.load(), 1))


def search(text):
    """The numbered bookmarks whose title or url has the text."""
    return [(n, b) for n, b in numbered() if domain.matches(b, text)]


def remove(number):
    """Deletes bookmark `number`. Later ones move up by one."""
    bookmarks = storage.load()
    if not 1 <= number <= len(bookmarks):
        raise Error(f"no bookmark {number}")
    del bookmarks[number - 1]
    storage.save(bookmarks)
