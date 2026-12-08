# Shots · macOS

Driver for `kind: macos` (**shots → Driver contract**). Builds the app, launches it, shoots its main window with `screencapture`: window only, no shadow, no desktop.

## Needs

- Xcode (`xcodebuild`), `screencapture`, `swiftc`.
- **Screen Recording** for the terminal running Claude. Check: `<tmp>/perm.swift`, `swiftc <file> -o <tmp>/perm 2>/dev/null && <tmp>/perm` (compiled: `swift <file>` misses framework symbols):
  ```swift
  import AppKit
  print(CGPreflightScreenCaptureAccess(), AXIsProcessTrusted() != 0)
  ```
  First `false` → every shot skipped, `Screen Recording permission missing — System Settings › Privacy & Security › Screen Recording › <terminal app>`.
- **Accessibility** (second value) — needed for window size, steps, crop. Missing → only default-state, uncropped shots; the others skipped, `Accessibility permission missing — System Settings › Privacy & Security › Accessibility › <terminal app>`.

## Setup

None.

## Launch

- Project or workspace in `root`, scheme = `run`, else its app scheme.
- Build each side wanted, in parallel, `new` / `after` from the task tree's `root`, `before` from the base's (`&`, `wait`): `xcodebuild -scheme <scheme> -destination 'platform=macOS' -derivedDataPath <tmp>/dd-<side> -skipPackagePluginValidation build` + **build → Xcode cache**. App = the `.app` in `<tmp>/dd-<side>/Build/Products/Debug/`. Base build failed → retry once, else `before` failed.
- One side at a time, `new` or `after` first, then `before`: same bundle id, same data.
- `open -n <app> --args -ApplePersistenceIgnoreState YES -NSRequiresAquaSystemAppearance YES`: no restored window, light for this process only.
- Every 0.5 s, ≤ 20 s: PID = `pgrep -n -f <app>/Contents/MacOS/`, then main window id (**Window id**, ≠ 0). None → every shot of that side skipped, `app won't start`.
- Accessibility → System Events: `set position of window 1 of (first process whose unix id is <pid>) to {40, 60}`, `set size … to {1280, 800}`, both sides.

## Shoot

1. **Window id** — `<tmp>/win.swift`, compiled once like `perm`, run `<tmp>/win <pid>`:
   ```swift
   import AppKit
   let pid = Int(CommandLine.arguments.dropFirst().first ?? "") ?? 0
   let all = CGWindowListCopyWindowInfo(.optionOnScreenOnly, kCGNullWindowID) as NSArray? as? [[String: Any]] ?? []
   func area(_ w: [String: Any]) -> Double { let b = w["kCGWindowBounds"] as? [String: Double] ?? [:]; return (b["Width"] ?? 0) * (b["Height"] ?? 0) }
   let main = all.filter { $0["kCGWindowOwnerPID"] as? Int == pid && $0["kCGWindowLayer"] as? Int == 0 }.max { area($0) < area($1) }
   print(main?["kCGWindowNumber"] as? Int ?? 0)
   ```
2. **Steps** — System Events on that process: click the UI element by accessibility identifier (`value of attribute "AXIdentifier"`), else name or description; `keystroke`, `key code`. Not found → skipped. Wait until the window settles, re-read the id after each step (sheets, new windows).
3. **Capture** — `screencapture -l <id> -o -x {out}/<id>-<state or step>-<side>.png`. Behavior → one shot after each step. "could not create image" → skipped, Screen Recording reason.
4. **Crop** — element AX `position` and `size` minus the window's, × scale (PNG pixel width ÷ window width): `sips -c <h> <w> --cropOffset <y> <x>`.

## Rules

- Quit after each side by PID only: `kill <pid>`, wait until `kill -0 <pid>` fails, ≤ 10 s, else `kill -9 <pid>`. Never quit by bundle id: hits the user's own instance. Never two sides running at once.
- Never edit the app, add launch arguments it reads, or fake data.
- Never change a system setting, appearance or permission: missing → skipped with its reason.
- Same window size, position, appearance both sides.
- Delete `<tmp>` (derived data, scripts) after, whatever happened.
