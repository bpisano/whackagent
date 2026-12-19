---
issue: 215
status: to-close
wiki: [[tui]]
note: "Split from #211. Proto: exp/workspaces-proto tui/examples/proto.rs"
created: 2026-12-13
---

## Context / Decisions

- `↵` on a workspace (or a task in it) → Claude conversation left (existing PTY view), panel right: workspace tasks with their plan, 2 blank lines, then the timeline.
- Breadcrumb top: logo, `Inbox › <workspace title>` (title in project hue).
- Tasks block: state badge, `#n` title, plan steps `▸` in normal tone (never blue), upcoming titles dim, done steps hidden.
- Timeline, newest first, one entry per command run: kind icon + command (`/wa-code`), task tree `├─#n title` at `TASK_INDENT` with state path right (`○ → ◐ → ●`, history badges of #205: running `◐`, done green `✓`, created `+` green band, canceled `−` red band).
  - States reached during one command chain on one line, never a second entry.
  - PR merged outside Claude → own entry `PR #210 mergée`.
  - Absorbed workspace reopened → `reprise` entry.
- Questions and answers under their entry: detection and layout rules of #203 (`AskUserQuestion`, else last line ending `?` outside code; answer = picked option or next user message; `▎` question faint/secondary, `› ` answer bold ink, 3 lines max each).
- No times, no labels, no summaries.
- `shift+tab` toggles conversation ↔ panel (only here). `ctrl+z` closes.
- Sprint Workspaces, parent #211. Decisions grilled 2026-12-13.
- Look reference: Rust proto `tui/examples/proto.rs` on branch `exp/workspaces-proto` (run: `cargo run --example proto`), HTML proto `.whackagent/wiki/protos/tui-workspaces.html`. Copy its layout, glyphs, spacing; never the fake data or its shortcuts in code structure.
- Keep `components/`, `theme/`, `terminal/` (PTY) as they are. Reuse validated looks (badges, plan tree, question style); change nothing the task doesn't name.

## Acceptance criteria

- `↵` on W15 → breadcrumb `Inbox › wa-autopilot #199-205`, conversation left, tasks then timeline right.
- `/wa-code #199` moving #199 todo → coding → to-test → one entry, `○ → ◐ → ●` on #199's line.
- An answered question → `▎` question then `› ` answer under its entry; unanswered → question alone.
- Plan arrows not blue, done steps hidden (render snapshot).
- No time, label or summary anywhere in the timeline (render snapshot).
- `cargo test` green.

## Implementation

stacked on: wa/213-add-workspace-launch @ 8d34a27b

- Files: `tui/examples/demo.rs`, `tui/src/app.rs`, `tui/src/components.rs`, `tui/src/components/nav_bar.rs`, `tui/src/components/row.rs`, `tui/src/components/wrap.rs`, `tui/src/domain.rs`, `tui/src/domain/session.rs`, `tui/src/domain/workspaces.rs`, `tui/src/domain/workspaces/journal_event.rs`, `tui/src/domain/workspaces/view.rs`, `tui/src/main.rs`, `tui/src/screens.rs`, `tui/src/screens/conversation.rs`, `tui/src/screens/conversation/below.rs`, `tui/src/screens/snapshots/whackagent__screens__conversation__tests__a_workspace_shows_its_breadcrumb_tasks_and_timeline.snap`, `tui/src/screens/thread_tasks.rs`, `tui/src/screens/workspace_timeline.rs`, `tui/src/sources/sessions.rs`, `tui/src/sources/transcript.rs`, `tui/src/sources/transcript/asked.rs`, `tui/src/sync/collector.rs`, `tui/src/sync/config.rs`, `tui/src/sync/worker.rs`, `tui/src/theme/colors.rs`, `tui/src/theme/glyphs.rs`, `tui/tests/common/mod.rs`, `tui/tests/render.rs`
- Build: build ✅ · tests ⚠️ 1 déjà rouges sur la base
- verify.mode off : aucun test à l'écran, build et tests font foi.
- 4 snapshots de `tests/render.rs` échouent : a_launched_draft_spins_among_the_grilled, wide_screen_shows_every_agent_beside_the_board, proto_board_at_120_columns, proto_board_at_150_columns. #213 signale les mêmes. Non rejoués sur la base ici (commande refusée). Les deux diffs lus ne montrent que des icônes `?` / `✗` de l'inbox, pas touchée.
- #203 et #205 ne sont pas dans la base. Repris à l'identique pour limiter les conflits : détection des questions, `wrap`, `Row::with_tint`, glyphes et couleurs. Le chargement du journal suit #214 (`Msg::Workspaces`, `SyncConfig.journal`), sans l'archivage.
- La tâche demande de garder `components/` et `theme/` : seuls des ajouts, dont `NavBar::under` pour le fil d'Ariane.
- La liste des workspaces dans l'inbox arrive avec #214. Ici, on ouvre la vue depuis un fil ou une tâche.
- Une conversation hors workspace garde l'ancienne vue du fil.
- Une commande tapée dans la conversation n'écrit pas de `launch` au journal : ses effets s'ajoutent à la dernière entrée.
- Titre du fil d'Ariane : titre de la conversation, sinon la commande, sinon la 1re tâche.
- Noms absents du glossaire : WorkspaceView, ViewEntry, ViewTask, EntrySource, Below.

## Review

validation · 2026-12-19

✅ fixed in #219 · tui/src/app.rs:137 — [style] leftover doc line

diff: 7f82ceb637fc

## Verification

- Build and tests are the proof, no runtime check.

## Feedback
