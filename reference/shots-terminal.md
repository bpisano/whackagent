# Shots · Terminal

Driver for `kind: terminal` (**shots → Driver contract**). Runner: `vhs`. `tmux` holds the app on a fixed grid, takes the keys, gives the text. `vhs` attaches to it and shoots: xterm.js draws the cells, so colors, wide glyphs and box drawing stay aligned.

## Needs

- `tmux`, `vhs` (pulls `ttyd`, `ffmpeg`, Chromium on first run), ImageMagick (`magick`).
- Missing → every shot skipped, `<tool> missing — brew install tmux vhs imagemagick` (Linux: distro `tmux ttyd ffmpeg imagemagick`, `go install github.com/charmbracelet/vhs@latest`).

## Setup

None.

## Launch

- `{tmp}` = `{out}/.term/<side>/`, one per side: nothing shared between sides.
- Grid `C`×`R` = 120×30. Same grid, data and env both sides.
- **Build** first, outside tmux, in `<worktree>/<root>`, own timeout 10 min. `build.command` when set, else first that fits: `cargo build --release`, `go build -o {tmp}/app .`, `swift build -c release`, `npm run build` (when the script exists). Fails or times out → skipped `build failed`.
- Command = `run`. Empty → the built binary (`target/release/<bin>`, `{tmp}/app`, `.build/release/<product>`), else `node` on `package.json` `bin`/`main`. Never `cargo run`, `go run`, `swift run`, `npm start`: keys would go to the build.
- Own tmux server per side, never the user's. `$T` below = `tmux -L wa-shot-<side> -f /dev/null`, written out in full (zsh never splits a variable).
  ```
  $T new-session -d -s app -x C -y R -c <worktree>/<root> "<command>"
  $T set -g status off ; $T set -g window-size manual ; $T set -as terminal-features ',*:RGB'
  ```
- **Settle** — clock starts at launch. `$T capture-pane -p` twice, 300 ms apart, until equal. > 15 s → skipped `app never settled`. Pane dead → skipped `app exited`.

## Shoot

Sides in order: `after` (or `new`) first, its `{tmp}` kept, then `before`. Per state or step, in order, one session per side. Behavior: 2–3 frames, same crop.

1. **Reach** — keys from the request: `$T send-keys -t app Down Enter`, text `send-keys -l "abc"`. Settle.
2. **Text** — `$T capture-pane -p -N > {tmp}/<step>.txt`: anchors for crop and checks.
3. **Render** — `{tmp}/<step>.tape`, `vhs {tmp}/<step>.tape`:
   ```
   Output {tmp}/<step>.gif
   Set FontSize 16
   Set Padding 0
   Set Width <C×11>
   Set Height <R×22>
   Hide
   Type "stty size > {tmp}/grid; $T attach -t app" Enter
   Sleep 1s
   Screenshot {tmp}/<step>.png
   ```
   Font: vhs default (JetBrains Mono, else DejaVu Sans Mono / Menlo). Box drawing = xterm.js glyphs, cell-aligned.
4. **Cell** — `stty size` in `{tmp}/grid` = `rows cols` of the vhs terminal. `cw` = image width ÷ cols, `ch` = height ÷ rows.
5. **Crop** — app area first: `magick <png> -crop <C·cw>x<R·ch>+0+0 +repage`.
   - Request `crop: <Part>` → its anchor: a title or label the Part's code renders, found in `<step>.txt`. Region = the box-drawing frame around it (`┌╭` … `┘╯`), else the anchor's rows, full width.
   - Rows and cols start at 0. Cols = display columns, not characters: count with `wcwidth` (wide glyph, CJK or emoji = 2) for anchor and frame.
   - Region rows `r1..r2`, cols `c1..c2` → `-crop <(c2−c1+1)·cw>x<(r2−r1+1)·ch>+<c1·cw>+<r1·ch>`. Same region both sides, from `{out}/.term/<after|new>/<step>.txt`.
   - Anchor not found → skipped `<Part> not on screen`.
6. **Write** `{out}/<id>-<state or step>-<side>.png`.

## Rules

- `$T kill-server` after each side, whatever happened. Never the default tmux server.
- `{out}/.term/` deleted after both sides: tapes, gifs, text, raw PNGs, built binary.
- Never `freeze`, `aha` or an SVG renderer: box drawing breaks, wide glyphs drift.
- Never edit the app, its config or data for a shot. Never fake input files.
- Never mix grids, fonts or renderers inside a pair.
