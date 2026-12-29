---
id:                     # files backend: set by `wa ids`, never by hand, never reused. github: drop it.
title:                  # verb + thing, ≤ 5 words ("Fix flaky CLI tests", not "Tests turn red at random")
summary:                # ≤ 8 words, the goal plain — never the mechanism, never repeat the title
size: medium            # quickwin | medium | large  → 🟢 | 🟡 | 🔴 in backlog list
type:                   # feature | improvement | bug | refactor — one, set by the grill
sprint:                 # OPTIONAL human title grouping big work ("Login refacto").
                        # Empty = standalone task. Sprint exist because task name it —
                        # no sprint file, no create command.
blocked_by: []          # slugs of tasks that must be merged first.
                        # github backend: title, summary, size, sprint, blocked_by live on the
                        #   issue — drop these six lines (type too), write `issue: <n>` instead.
status: draft           # draft | grilling | todo | coding | to-test | to-close | done | canceled
                        #   draft    = idea, not grilled yet → /wa-task
                        #   grilling = grill running (lock)
                        #   todo     = grilled, ready → /wa-autopilot
                        #   coding   = agent coding it (lock)
                        #   to-test  = coded, YOU test it → /wa-feedback or /wa-close
                        #   to-close = spec OK + verifier passed, you retest → /wa-close
                        #   done     = closed by /wa-close (PR flow: PR merged)
                        # github backend: pushed status moves the board card (hook).
                        # PR flow = github / plane, or files with a GitHub origin.
pr:                     # files + GitHub origin: PR number, written by the first round.
                        #   Merged → done, closed unmerged → todo (hook). Drop otherwise.
wiki:                   # [[page]] refs, comma-separated
note:                   # free-form trigger / context (optional, not auto-evaluated)
created:                # YYYY-MM-DD
---

## Context / Decisions

<!-- Fill by /wa-task. What, why, scope (YAGNI), decisions resolved in grill. -->

## Acceptance criteria

<!-- Fill by /wa-task. Observable checks mean "done" — each one thing you see
     on screen or state input must produce. wa-verifier drive these on device. -->

## Implementation

<!-- Fill by /wa-autopilot. Approach, files touched, build proof, notes from wa-implementer. -->

## Review

<!-- Fill by /wa-close review. Findings tagged by
     lens (style / elegance / structure / correctness) + what autofix changed, one block per
     round. -->

## Verification

<!-- Fill by /wa-autopilot runtime proof (implementer CHECKS ✅/❌) + /wa-feedback rounds. -->

## Feedback

<!-- Fill by /wa-feedback, one block per round: what you asked (your words), triage
     (defect / adjustment / new scope / rule), what changed, review + verify verdicts,
     any rule promoted into convention module. Rounds append, never overwrite. -->