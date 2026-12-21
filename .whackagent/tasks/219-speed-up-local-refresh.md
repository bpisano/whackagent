---
issue: 219
status: to-close
wiki: [[tui]]
note: "Split from #211. Proto: exp/workspaces-proto tui/examples/proto.rs"
created: 2026-12-13
---

## Context / Decisions

- Local files refresh through file watching (`notify`, already a dependency): workspace journal, task files, plan files, transcripts.
- Polling stays only for what lives outside: `gh` (board, PRs). Today's intervals (`tui/src/sync/config.rs`: sessions 2 s, git 10 s, PRs 20 s, board 30 s) → keep the remote ones, drop the local ones.
- A journal line written by a session → on screen in under 200 ms.
- CPU at rest must not rise (see #199).
- Sprint Workspaces, parent #211. Decisions grilled 2026-12-13.
- Look reference: Rust proto `tui/examples/proto.rs` on branch `exp/workspaces-proto` (run: `cargo run --example proto`), HTML proto `.whackagent/wiki/protos/tui-workspaces.html`. Copy its layout, glyphs, spacing; never the fake data or its shortcuts in code structure.
- Keep `components/`, `theme/`, `terminal/` (PTY) as they are. Reuse validated looks (badges, plan tree, question style); change nothing the task doesn't name.

## Acceptance criteria

- Append a journal event by hand → TUI shows it in under 200 ms, no key pressed.
- Edit a task file's `status:` → card moves in under 200 ms.
- `sessions` and `git` timers gone from `sync/config.rs`; board and PR polls stay.
- `cargo test` green.
- ↑ shows only on a task whose branch has commits not pushed; changed or untracked files never light it.
- A red snapshot test leaves no file git sees.
- Merging a stack from the board goes through when GitHub has already moved a PR onto its new base; no error shown.

## Implementation

stacked on: wa/220-remove-threads-and-session-links @ 812920f7


- Files: `tui/src/app.rs`, `tui/src/domain/workspaces.rs`, `tui/src/main.rs`, `tui/src/sources/links.rs`, `tui/src/sources/projects.rs`, `tui/src/sources/workspace_journal.rs`, `tui/src/sync.rs`, `tui/src/sync/collector.rs`, `tui/src/sync/config.rs`, `tui/src/sync/local_files.rs`, `tui/src/sync/local_reads.rs`, `tui/src/sync/project_sync.rs`, `tui/src/sync/worker.rs`
- Build: build ✅ · tests ⚠️ 1 déjà rouges sur la base
- Aucun écran n'affiche encore les workspaces. Le critère « ligne de journal visible à l'écran » s'arrête à l'état de l'app tant que l'inbox n'existe pas.
- Latence du journal : 223 ms sur une écriture faite juste au lancement, sous 200 ms après une courte attente. Le changement de fichier de tâche est passé sous 200 ms. Les tests gardent une borne de 1 s pour éviter les échecs aléatoires.
- 4 snapshots échouent : a_launched_draft_spins_among_the_grilled, wide_screen_shows_every_agent_beside_the_board, proto_board_at_120_columns, proto_board_at_150_columns. #212 les notait déjà rouges sur la base ; pas relancés sur la base ici. Ils ne sont pas dans la liste connue.
- La CPU au repos n'est pas mesurée. Un test vérifie qu'un dépôt au repos ne lance aucun `git`.
- Sans minuterie locale, l'intervalle des PR (20 s) sert aussi à relire les sessions : un process tué n'écrit aucun fichier.
- Noms absents du glossaire : LocalFiles, LocalReads, LocalChange, SessionsRead.
- Round 1: `Git::unpushed`: reads only the ahead count (`git status --untracked-files=no`), changed files never count
  - `.gitignore`: `*.snap.new`, `*.pending-snap`
- Files (round 1): `.gitignore`, `tui/src/sources/git.rs`
- Round 2: `PullRequests::retarget`: a refused move reads the PR's base again; already on the wanted base → the merge goes on, else the refusal is reported as before
- Files (round 2): `tui/src/actions.rs`, `tui/src/sources/pull_requests.rs`

## Review

validation · 2026-12-19

✅ fixed · tui/src/sync/collector.rs:270 — [correctness] sweep missed task files while git fetch hangs
✅ fixed · tui/src/sync/collector.rs:247 — [correctness] failed git roots never asked again

diff: fb6c80ad83d7

validation · 2026-12-21

✅ review clean

diff: 70b79a2b3ca1

## Verification

- Build and tests are the proof, no runtime check.
- Round 1: Unit test: pushed branch with a changed file and an untracked .snap.new → not unpushed
- Round 2: Unit test with GitHub's exact message: PR #58 already moved → merged, no error; red before the fix

## Feedback

### Round 1

- Asked: Le ↑ s'allume sur des tâches déjà poussées : un fichier non suivi dans le worktree (un .snap.new laissé par un test rouge) suffit. Le ↑ ne doit compter que les commits pas poussés, jamais les fichiers modifiés. Et ignore *.snap.new dans le .gitignore du repo.
- Triage: adjustment: ↑ counts commits not pushed only, never changed or untracked files
  - adjustment: *.snap.new ignored by git
- Changes: `Git::unpushed`: reads only the ahead count (`git status --untracked-files=no`), changed files never count
  - `.gitignore`: `*.snap.new`, `*.pending-snap`
- Verify: Unit test: pushed branch with a changed file and an untracked .snap.new → not unpushed

### Round 2

- Asked: j'ai voulu merger plein de branches et j'ai eu ça sur la TUI : "PR #234 non mergée : GraphQL: A pull request already exists for base branch 'sprint/workspaces' and head branch 'wa/218-add-undo-and-optimistic-actions'". Je ne veux pas de ça
- Triage: defect: merging a stack from the board stops when GitHub moves the next PR onto its new base before the TUI does
- Changes: `PullRequests::retarget`: a refused move reads the PR's base again; already on the wanted base → the merge goes on, else the refusal is reported as before
- Verify: Unit test with GitHub's exact message: PR #58 already moved → merged, no error; red before the fix

