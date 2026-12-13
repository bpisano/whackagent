"""Command line: parses arguments, calls the service, prints. No rules, no files."""

import argparse
import sys

from . import service
from .domain import Error


def show(numbered):
    for number, bookmark in numbered:
        print(f"{number}. {bookmark.title} <{bookmark.url}>")


def parser():
    root = argparse.ArgumentParser(prog="bookmarks")
    commands = root.add_subparsers(dest="command", required=True)
    add = commands.add_parser("add")
    add.add_argument("url")
    add.add_argument("title")
    commands.add_parser("list")
    commands.add_parser("search").add_argument("text")
    commands.add_parser("remove").add_argument("number", type=int)
    return root


def run(args):
    if args.command == "add":
        print(f"added {service.add(args.url, args.title)}")
    elif args.command == "list":
        show(service.numbered())
    elif args.command == "search":
        show(service.search(args.text))
    elif args.command == "remove":
        service.remove(args.number)
        print(f"removed {args.number}")


def main(argv=None):
    try:
        run(parser().parse_args(argv))
    except Error as error:
        sys.exit(f"error: {error}")
