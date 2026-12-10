#!/usr/bin/env python3
"""todo — a tiny todo list on the command line.

    todo.py add "<text>"   add a todo
    todo.py list           list todos, in the order added
    todo.py done <n>       mark todo n done

Todos are stored as JSON in $TODO_FILE, default `todos.json` in the current folder.
"""

import argparse
import json
import os
import sys
from pathlib import Path


def store_path():
    """Where the todos live."""
    return Path(os.environ.get("TODO_FILE", "todos.json"))


def load():
    """Every todo, oldest first. No file yet → none."""
    path = store_path()
    return json.loads(path.read_text()) if path.exists() else []


def save(todos):
    """Writes every todo back to disk."""
    store_path().write_text(json.dumps(todos, indent=2) + "\n")


def line(number, todo):
    """One todo as shown by `list`: `1. [x] Buy milk`."""
    mark = "x" if todo["done"] else " "
    return f"{number}. [{mark}] {todo['text']}"


def add(args):
    todos = load()
    todos.append({"text": args.text, "done": False})
    save(todos)
    print(f"added {len(todos)}")


def show(_args):
    for number, todo in enumerate(load(), 1):
        print(line(number, todo))


def done(args):
    todos = load()
    if not 1 <= args.number <= len(todos):
        sys.exit(f"no todo {args.number}")
    todos[args.number - 1]["done"] = True
    save(todos)
    print(f"done {args.number}")


def main(argv=None):
    parser = argparse.ArgumentParser(prog="todo")
    commands = parser.add_subparsers(dest="command", required=True)
    add_parser = commands.add_parser("add")
    add_parser.add_argument("text")
    add_parser.set_defaults(run=add)
    commands.add_parser("list").set_defaults(run=show)
    done_parser = commands.add_parser("done")
    done_parser.add_argument("number", type=int)
    done_parser.set_defaults(run=done)
    args = parser.parse_args(argv)
    args.run(args)


if __name__ == "__main__":
    main()
