# Components

Every shape the user sees. Labels follow **voice → Language**.

## Task ref

In a sentence: `#42 Add Apple login` (`files`: `3 Add Apple login`).

## Task line

```
● #42 · **Add Apple login** · Login refacto · ⛔ #12 · alice@mbp 2h
```

- `<state> <id> · **<title>**`, state = the TUI's glyph: `✎` draft · `○` todo · `⠋` coding · `●` to test · `` to close · `?` question · `✗` blocked or skipped. Done: no glyph. Never the size.
- Then what applies, in order:
  - `· <sprint>`: dropped in its sprint view
  - `· ⛔ #12`: open blockers
  - `· <owner> <age>`: lock held
  - `· ⇡ #42`: stacked on #42
- Id: `files` → `3 ·`, `board` → `#42 ·`.

## Task list

N tasks.

```
⠋ 5 · **Add circuit menu** · Circuits · autopilot 12 min
○ 1 · **Add Apple login** · Login refacto
    Sign in with Apple on login screen

✎ idea · ○ todo · ⠋ coding · ● to test ·  to close · ? question · ✗ blocked
🏁 Login refacto 0/1 (1 todo)
```

- **Task line** + `summary` indented 4 for todo. Never the body.
- Lifecycle, then priority order. Done: recent few. Legend below.
- One 🏁 line per sprint in play: `🏁 <sprint> <done>/<total> (<n> <state>, …)` minus canceled. Sprint view → on top.

## Question

```
**Where does the token live?**
→ **Keychain** (recommended): UserDefaults lands in backups.
  Alt: memory only, re-login every cold start.
```

- Recommendation always, one-line grounded why. Real alternative → `Alt:`.
- No basis → cheapest to undo, flagged guess. Options differ by mechanism → **Sketch** under each.

## Sketch

`Sync : headers → save → bodies → save`

- Flow → arrow line. Branches → ASCII (`─│└▶`), ≤ 8 lines. Logic → pseudo-code, ≤ 6 lines.
- Real types or glossary terms. Never mermaid. PR → **how-it-works**.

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

- One row per change. Yes → run all. Batch waves: `wave 1 (∥): #42 · #43` / `wave 2: #44 ⇡ #42` / `skipped: #48 ⛔ #12`.

## Glossary rows

```
+ Screen · Login screen — email + password · `LoginView`
~ Concept · Inbox → Boîte de réception (Never: Inbox)
```

- `+` add, `~` change. Shown at skill end.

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

- `branch: wa/42-add-apple-login, you're on it`
- `test branch: sprint/login-refacto-test = sprint + #42 · #43, you're on it`
- Problem → `⚠️` + what + why: `#45 not in: conflicts with #42`.

## Status line

`build ✅ · tests ✅ · run ✅`

- `✅` / `❌` / `yours`. Never claim an unrun check.

## Next

Every skill's last line: `→ next: /wa-autopilot 42`. One command, ≤ one alt.

## Report

Round end: `/wa-autopilot`, `/wa-feedback`.

```
● #42 · **Add Apple login** · Login refacto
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
- The reply itself, hook-checked.
- **Done**: app changes, ≤ 5. **To test**: unproven criteria + regression zones; all proven → one smoke test.
- `✅ agent:` what the runtime check proved. Then **Branch line**, **Status line**, **Next**.
- Test branch round: one line a fix: `#11 Add Apple login : button lower`, then **Status line**, **Next**.

## Close report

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
📝 note « keep the old API name » : followed

→ next: merge https://github.com/acme/app/pull/22
```

- One head line per outcome. One task → `✅ #42 **Add Apple login** · PR #57 ready`.
- PRs in merge order, columns. `· merge in order` when stacked. No PR → `branch → target`.
- `⛔` = not closed: findings numbered, then tasks stacked above.
- `⚠️` = user must act: retest, failed step, file left out. `📝` = per user note.
- Fine → never shown: fixed, skipped by design, 🟡. One raw URL in **Next**: first PR.

## Batch report

`/wa-autopilot`, saved to `{reports}/autopilot-<date>.md`:

```
# Autopilot · 2026-09-18 · 🏁 Login refacto 2/3

● #42 · **Add Apple login**
● #44 · **Add Apple onboarding** · ⇡ #42
? #45 · **Add password reset**

test branch: wa/autopilot-2026-09-18-test = #42 · #44 — you're on it

---
<Report per delivered task>

---
<Question per blocked task>

→ next: /wa-close 42
```

- Recap = **Task lines**, the glyph says the outcome, by sprint. Screen: To test grouped (≤ 5 lines a task), **Status line**, test branch, then each open question; full reports stay in the file.
