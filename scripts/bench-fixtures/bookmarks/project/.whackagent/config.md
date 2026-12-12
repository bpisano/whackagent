---
# whackagent config — bench fixture. `whackagent_version` stamped by scripts/bench per ref.
whackagent_version: ""
discussion_language: en
code_language: en
ui_strings_language: en
pr_language: en
pr_screenshots:
  mode: off
primary_language: generic
project_kind: cli

paths:
  backlog: .whackagent/BACKLOG.md
  tasks: .whackagent/tasks
  wiki: .whackagent/wiki
  reports: .whackagent/reports
  conventions: .whackagent/conventions

tasks:
  backend: files

review:
  modules: [generic.md, glossary.md, layering.md]

build:
  command: "python3 -m compileall -q bookmarks"
  test_command: "pytest -q tests"

verify:
  mode: off

surfaces: []

commit:
  auto_commit_after_validation: true
  steps: on

branch:
  per_task: false
  base: main

close:
  strategy: merge
  target: main
  delete_branch: auto

compress_wiki: false
---

# Project config

Bench fixture: a small bookmark manager, four layers. Run unattended by scripts/bench, nobody answers questions.
