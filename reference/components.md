# Components

Every shape the user sees. Labels follow **voice → Language**.

## Task ref

In a sentence: `#42 Add Apple login` (`files`: `3 Add Apple login`).

## Task line

```
#42 · 🟢 **Add Apple login** · Login refacto · ⛔ #12 · 🔒 alice@mbp 2h — to test
```

- `<id> · <size> **<title>**`, then what applies, in order:
  - `· <sprint>` — dropped in its sprint view
  - `· ⛔ #12` — open blockers
  - `· 🔒 <owner> <age>` — lock held; stale → `🔒⏳`
  - `· ⇡ #42` — stacked on #42 (+ `⛔ #42` while open)
  - `— <outcome>` — only in **Batch report**
- Id: `files` → `3 ·`, `board` → `#42 ·`.

## Task list

N tasks.

```
### Todo

1 · 🟢 **Add Apple login** · Login refacto
    Sign in with Apple on login screen

🟢 quick win · 🟡 medium · 🔴 large
🏁 Login refacto — 0/1 (1 todo)
```

- **Task line** + `summary` indented 4. Never the body.
- One section per non-empty state, lifecycle order. Done: recent few.
- Priority order; indexes run on. Legend once, below.
- One 🏁 line per sprint in play: `🏁 <sprint> — <done>/<total> (<n> <state>, …)` minus canceled. Sprint view → that line on top.

## Question

```
**Where does the token live?**
→ **Keychain** (recommended) — UserDefaults lands in backups.
  Alt: memory only — re-login every cold start.
```

- Recommendation always, one-line grounded why. Real alternative → `Alt:`.
- No basis → cheapest to undo, flagged guess.
- Named options → numbered, recommended first. Differ by mechanism → **Sketch** under each.

## Sketch

`Sync : headers → save → bodies → save`

- Flow → arrow line. Branches, states → ASCII (`─│└▶`), ≤ 8 lines, no emoji.
- Logic → pseudo-code. Contract → real code, cut → `…`. ≤ 6 lines.
- Names: real types or glossary terms.
- Terminal: never mermaid. PR → **how-it-works**.

## Warning

`⛔ blocked by #12 Add Apple login — code it first?` + `ok?`

- Icon, what, consequence. `ok?` only if user decides.

## Cleanup

`🧹 5 branches · 2 worktrees · 1 Xcode cache · 3.1 GB freed`

- Zero counts dropped.

## Plan

```
project : whackagent board (new)
ok? [y/n]
```

- One row per change. Yes → run all.
- Batch waves: `wave 1 (∥): #42 · #43` / `wave 2: #44 ⇡ #42` / `skipped: #48 ⛔ #12`.

## Glossary rows

```
+ Screen · Login screen — email + password · `LoginView`
~ Concept · Inbox → Boîte de réception (Never: Inbox)
```

- `+` add, `~` change. Written, shown at skill end.

## Progress

Mid-run: `⏳ #42 verify — round 2`.

## Findings

```
🔴 AuthStore.swift:42 — token in UserDefaults → Keychain
🟠 LoginView.swift:18 — [style] force unwrap → guard
```

- Severity first: 🔴 critical · 🟠 major · 🟡 minor. ≤ 12 words. Clean → `✅ review clean`.
- User decides → ends with the pick: `fix` / `accept` / `→ /wa-task`.

## Branch line

Always in a **Report**.

- `branch: wa/42-add-apple-login — you're on it`
- `test branch: sprint/login-refacto-test = sprint + #42 · #43 — you're on it`
- Problem → `⚠️` + what + why: `#45 not in — conflicts with #42`.
- Batch report → task's own branch.

## Status line

`build ✅ · tests ✅ · run ✅`

- `✅` / `❌` / `yours`. Never claim an unrun check.

## Next

Every skill's last line: `→ next: /wa-code 42`. One command, ≤ one alt.

## Report

Round end: `/wa-code`, `/wa-feedback`.

```
🟢 #42 · **Add Apple login** · Login refacto — to test
    Sign in with Apple on login screen

**Done**
- Apple button on login (`LoginView`)

**To test**
- [ ] Cancel sheet → stays on login

✅ agent: tap Apple → sheet → Home

build ✅ · tests ✅ · run ✅
→ next: test it, then /wa-feedback 42 or /wa-close 42
```

- Header = **Task line** + summary. Feedback → `· round <n>`, **Asked** above Done.
- **Done**: app changes, ≤ 5 bullets.
- **To test**: unproven criteria + regression zones. All proven → `nothing required` + one smoke test.
- `✅ agent:` what the runtime check proved.
- Then **Branch line**, **Status line**, **Next**. Files → saved report only.
- Test branch round: one line a fix: `#11 Add Apple login : button lower`, then **Status line**, **Next**.

## Landing

`/wa-close`, last. No fence.

```
✅ 2 tasks ready · **TUI** · merge in order
  1.  #10  Add task collection  PR #22
  2.  #11  Add board view       PR #23

⛔ #12 **Add agents panel** : 1 point to decide, back to test
  1.  Panel doesn't scroll
#14 not closed: stacked above #12.

⚠️ retest #11 : done tasks sort by date, newest on top
⚠️ #10 shot failed : Agents panel · PR without image
⚠️ fix(#13) spacing : stays on sprint/tui-test
⛔ fix(#11) sort : applies nowhere

→ next: merge https://github.com/acme/app/pull/22
```

- One head line per outcome. One task → `✅ #42 **Add Apple login** · PR #57 ready`.
- PRs in merge order, columns. `· merge in order` when stacked. No PR → `branch → target`.
- `⛔` = not closed: findings numbered, then tasks stacked above.
- `⚠️` = user must act: `BEHAVIOR:` retest, failed step or shot, action outside code.
- Fine → never shown. One raw URL in **Next**: first PR.

## Batch report

`/wa-autopilot`, saved to `{reports}/autopilot-<date>.md`:

```
# Autopilot · 2026-09-18 · 🏁 Login refacto 2/3

#42 · 🟢 **Add Apple login** — to test
#44 · 🟡 **Add Apple onboarding** · ⛔ #42 · ⇡ #42 — to test
#45 · 🟢 **Add password reset** — blocked

test branch: wa/autopilot-2026-09-18-test = #42 · #44 — you're on it

---
<Report per delivered task>

---
<Question per blocked task>

→ next: /wa-close 42
```

- Recap = **Task lines** + outcome (`to test`, `blocked`, `skipped`), by sprint.
