# Shots · Android

Driver for `kind: android` (**shots → Driver contract**). Drive only: mobile-mcp taps the app, `adb` writes the files.

## Needs

- `adb`, `aapt2` (SDK build-tools: `$ANDROID_HOME/build-tools/<latest>/aapt2` when not on `PATH`), mobile-mcp: `ToolSearch` `select:mobile_use_device,mobile_install_app,mobile_launch_app,mobile_list_elements_on_screen,mobile_click_on_screen_at_coordinates,mobile_type_keys,mobile_take_screenshot`.
- Serial from `adb devices`, per surface `target`: `emulator` or `simulator` → `emulator-*`, `device` → any other, no `target` → first listed. Several → the first, for every shot. None → every shot skipped, `no emulator or device`.
- Gradle project in `root`. App module = the one applying `com.android.application`.

## Setup

None.

## Launch

- Every device command → `adb -s <serial>`, written below without it.
- **Device state**, once, before the first side, kept for both. Note first (**Rules**): `shell cmd uimode night`, `shell settings get system accelerometer_rotation`, `user_rotation`, `shell settings get global sysui_demo_allowed`.
  - Portrait: `shell settings put system accelerometer_rotation 0`, `user_rotation 0`.
  - Light: `shell cmd uimode night no`. Dark only if a criterion says so.
  - Status bar demo mode: `shell settings put global sysui_demo_allowed 1`, then `shell am broadcast -a com.android.systemui.demo -e command <c>` for `enter`, `clock -e hhmm 0941`, `battery -e level 100 -e plugged false`, `network -e wifi show -e level 4`, `notifications -e visible false`.
- `mobile_use_device` on the serial, once.
- Per side wanted, `after`/`new` then `before`: build → install → `mobile_launch_app` with the package → **Shoot**.
  - **Build** — in that side's worktree, from `root`: `run`, else `./gradlew assembleDebug`. APK = `<app module>/build/outputs/apk/debug/*.apk`. Base build failed → every `before` skipped, `base build failed`. No APK → that side skipped, `no debug APK`.
  - **Install** — `uninstall <package>` (package from `aapt2 dump packagename <apk>`), then `mobile_install_app` with the APK path. Both sides start clean.

## Shoot

1. **Reach** — `mobile_list_elements_on_screen` first, target by resource-id, else text or content description. Coordinates only when none. `mobile_type_keys` for input. Same taps and data on each side.
2. **Settle** — re-list until the target element is there and the tree stops changing. Not found → skipped.
3. **Shoot** — `exec-out screencap -p > {out}/<id>-<state or step>-<side>.png`. Not `mobile_take_screenshot`: it returns an image, writes no file. Use it only to look.
4. **Crop** — element's UI-tree bounds, in screen pixels like the capture: `sips -c <h> <w> --cropOffset <y> <x> <file>`.
- Behavior → one file per step, `<id>-<n>-<side>.png`.
- Re-shoot → file present: reuse, change nothing.

## Rules

- After, whatever happened: demo mode `exit`, then night mode, `accelerometer_rotation`, `user_rotation`, `sysui_demo_allowed` back to the noted values.
- Uninstall only the surface package. Never wipe or reset the device.
