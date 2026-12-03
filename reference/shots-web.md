# Shots · Web

Driver for `kind: web` (**shots → Driver contract**). Runner: `playwright`. Dev server from the surface `run`, Playwright headless Chromium, one Node script a side.

## Needs

- Node. Playwright resolved from the task-side `root`: `node -e "require.resolve('playwright', { paths: ['<root>'] })"`, fallback `@playwright/test`. Neither → every shot of the surface skipped, `playwright missing: npm i -D playwright && npx playwright install chromium`.
- Chromium checked at launch (**Shoot** 1).

## Setup

None. Never adds Playwright to the project.

## Launch

- Worktree without `node_modules` (base) → install from its lockfile:
  - `package-lock.json` → `npm ci`
  - `pnpm-lock.yaml` → `pnpm i --frozen-lockfile`
  - `yarn.lock` → `yarn install --immutable` (Berry, `.yarnrc.yml`), else `yarn install --frozen-lockfile`
  - Failed → that side skipped.
- `set -m`, then `run` from `root` with `&`, output to `{out}/server-<side>.log`. Empty `run` → `npm run dev`. Keep its pid.
- URL = first `http://localhost:<port>` or `http://127.0.0.1:<port>` printed. None within 60 s, or exit → side skipped, `server did not start`.
- After, then before, never together: one server at a time. Stop = `kill -- -<pid>` (whole group). Port free before the next side starts; still bound → `kill` its listener (`lsof -ti :<port>`).
- Viewport fixed 1280×800, `colorScheme: 'light'`, `reducedMotion: 'reduce'`, device scale 1. Same on both sides.

## Shoot

1. **Write** `{out}/shoot-<side>.cjs`, never into the app. Playwright = `require(require.resolve('playwright', { paths: [<task root>] }))`, fallback `@playwright/test`, same on both sides. `chromium.launch({ headless: true })` in its own `try`: fail → every shot of the surface skipped, `chromium missing: npx playwright install chromium`. One context with the **Launch** settings.
2. **Per state** (screen, component) — new page:
   - `goto(<url><path>, { waitUntil: 'load' })`. Path = the screen's route, from the router in the diff or code.
   - Steps to reach the state, each as below.
   - **Settle** — `waitForLoadState('networkidle', { timeout: 5000 })`, timeout ignored (polling page), then `await page.evaluate(() => document.fonts.ready)`.
   - Screen → `page.screenshot({ path, animations: 'disabled' })`, viewport only.
   - Component → `locator.screenshot({ path, animations: 'disabled' })`, locator from the request's `crop:`, first that applies: `getByRole(role, { name })`, `getByTestId`, `getByText(text, { exact: true })`, CSS last. `waitFor()` first. Several matches → `.first()` only if the request names one.
3. **Behavior** — one page, after side only. Shot after each step: `<id>-<n>-after.png`.
4. **Steps** → actions on locators picked as for crop:
   - open / go to `<path>` → `goto`
   - click, tap, select → `click()` / `selectOption()`
   - type `<text>` in `<field>` → `getByLabel(field).fill(text)`
   - press `<key>` → `keyboard.press`
   - Then **Settle**.
5. **Run** — `node {out}/shoot-<side>.cjs`, from `root`. Each state in its own `try`: failure → that shot skipped with the error's first line, the others still run.
6. Files: `{out}/<id>-<state or step>-<side>.png`.

## Rules

- Never edit the app, its config or routes. No mock server, no fake data, no injected script or style.
- Page needs a login or remote data → skipped, never faked.
- Same viewport, scheme, steps and data on both sides.
- Clean, whatever happened: kill every server started, delete `shoot-*.cjs` and `server-*.log`.
