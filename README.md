# Startup Manager

A portable Windows startup manager built in Rust. Review what starts with Windows, disable unwanted entries, and restore changes from local backups.

![Compact startup table with native application icons and inline actions](docs/screenshots/v0.4.2/startup-dark.png)

Actual application client area rendered by the production CPU renderer. The 13 example registrations use installed Windows utilities and their real file icons; captures do not change startup configuration.

The list fills the window below a compact navigation strip. At 900 × 620 logical pixels all 13 examples fit without scrolling. At 1120 × 760 they also fit with the selected item's details open. A checked circle or minus circle indicates startup state, with full text on hover and in accessibility labels. Enable and Disable are available in each row.

Application icons come from executable/shortcut resources on a cached background worker. Missing or inaccessible targets use a standard application icon. Large inventories construct only visible rows; icon extraction and filesystem lookup never run during painting.

## What it manages

| Location | Actions |
| --- | --- |
| Current-user and all-user `Run` / `RunOnce` registry values, including the applicable 32-bit view | Disable, enable, remove, restore |
| User and common Startup folders, resolved through Windows known-folder APIs | Disable, enable, remove, restore; show `.lnk` targets when readable |
| Scheduled tasks with sign-in or boot triggers, including hidden tasks readable by the current account | Disable, enable, remove, restore |
| Automatic and disabled Windows services | Change automatic startup, restore the prior startup mode |

Search names, commands, locations and account scope; filter by enabled state. Add an executable to your own sign-in startup with **Add app**, or export a local JSON inventory from Settings.

This is an on-demand management window. Closing exits the application; it does not need a background tray process. Changing startup behavior does not uninstall an app, terminate a running program, or stop a running service. Changes take effect at the next applicable sign-in, boot or service start.

## Everyday use

1. Open `StartupManager-v0.4.3.exe`. When the first scan finishes, use **Disable** or **Enable** in an application's row. Opening the executable again brings back the existing window.
2. Select an entry to inspect its command/location and access **Copy details** or **Remove…**. **Close details** gives the entire list its height again.
3. Use **History → Restore** to undo a recorded change. Location notices open from the compact toolbar without taking permanent space from the list.

![Selected startup entry with its original command and recovery-backed removal](docs/screenshots/v0.3.0/selected.png)

The startup animation shows a steel power symbol with a queue of four apps under it while the first scan runs. An accent light runs once around the ring like a boot: each app's switch flips on as the light reaches it, the app lights up and a boot timeline under the name fills stage by stage. When the ring is complete the power bar lights, the steel takes on the accent and two rings pulse out. The symbol then flies toward you as an iris opens from it onto the startup list. Click anywhere or press **Escape** to run that ending at once. Turn off **Show splash screen on launch** under **Settings → Appearance** to start with the list. The app also starts with the list when Windows animation effects are disabled.

| Boot | Charge | Iris |
| --- | --- | --- |
| ![The power ring lights around as the queued apps switch on one by one](docs/screenshots/splash-opening.png) | ![The completed power symbol charges with the accent and pulses](docs/screenshots/splash.png) | ![The iris opens from the power symbol onto the startup list](docs/screenshots/splash-handoff.png) |

For protected tasks, all-user registry values and service changes, start the application with Windows' **Run as administrator**. Access failures are shown inline; the app does not silently elevate.

## Language and appearance

Open **Settings → Appearance** to select **English**, **Русский**, **Français**, **Deutsch**, **Español**, or **Italiano**, and choose **Light** or **Dark**. Changes apply immediately and save automatically. Dark is the default for new profiles and older settings without a saved theme. A saved Light or Dark preference applies to the launch scene, the main window, Settings, and dialogs.

The main window remembers its last normal position and size after a full restart. If a display was removed or its work area changed, the app fits the window within the closest available work area. Settings shares the main window.

Navigation, lists, filters, history, confirmations, the executable picker and update controls follow the selected language. Application names, commands, paths, downloaded release notes and detailed operating-system diagnostics retain their original content. Search also recognizes translated source/scope names. Interface rendering remains event driven; changing a preference does not add a timer or background redraw loop.

![Russian startup list in the light theme, rendered by the actual application](docs/screenshots/v0.3.0/startup-ru-light.png)

## Recovery

Settings, reports and recovery data are stored under `%LOCALAPPDATA%\StartupManager`. A journal is flushed before a mutation. Registry strings retain their original type and bytes; startup files retain their content with SHA-256 verification; tasks keep their XML; services retain the automatic/delayed startup configuration. Added apps also have an undo record.

Restore checks for stale commands, changed task/service state, modified backup files and destination collisions. It refuses to replace a newer entry. Windows startup-approval markers are respected when known, including entries disabled in Task Manager. Incomplete changes remain visible in History for inspection instead of being silently treated as completed. Keep the backups until recovery is no longer needed.

![History and recovery in the actual application](docs/screenshots/v0.3.0/history.png)

## Updates

The application uses the sibling **rust-auto-updator** core. Settings shows the installed version, **Check for updates**, a persistent **Check for updates on startup** preference enabled by default, and **Download and install** when a newer stable release is available. Checks run in a worker; downloads require a user action and display progress and errors.

The updater selects `StartupManager-vVERSION.exe` and `SHA256SUMS.txt` from this project's canonical GitHub release, verifies the asset, preserves application data, replaces the EXE after exit and restarts. Installation waits for pending startup mutations. No authentication token is required for public release checks. An unpublished repository or missing release is an unavailable update source, not an up-to-date result.

![Dark settings with the splash screen preference, installed version and update controls](docs/screenshots/v0.4.3/settings.png)

![Light settings with the same appearance and update controls](docs/screenshots/v0.4.3/settings-light.png)

Settings captured in isolated demo mode; network requests and installation are deliberately disabled in that mode. Online checks require a published release in the canonical repository.

## Build

Windows x64 and Rust 1.95 or newer are required. Rust 1.99.1 was exercised. Place the shared library beside this project:

```text
workspace/
  startup-manager/
  rust-auto-updator/
```

```powershell
cargo fmt --all --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
./scripts/package.ps1
```

Use `./scripts/package.ps1 -Offline` when dependencies are already cached. The release links the C runtime statically and produces `dist/StartupManager-v0.4.3.exe`, `SHA256SUMS.txt`, the GPLv3 license and third-party notices. CI checks out the shared updater at its pinned commit.

Refresh dependency license attribution with `python scripts/notices.py`. The [0.2.0 verification record](docs/VERIFICATION-v0.2.0.md) documents the earlier release baseline.

## Developer diagnostics

```powershell
# Read-only inventory; output may include local commands and account paths.
./dist/StartupManager-v0.4.3.exe --inventory

# Production UI and rasterizer, bounded render-save-exit, isolated example data.
./dist/StartupManager-v0.4.3.exe --capture E:\captures\startup.png startup
./dist/StartupManager-v0.4.3.exe --capture E:\captures\settings.png settings
./dist/StartupManager-v0.4.3.exe --capture E:\captures\splash.png splash
./dist/StartupManager-v0.4.3.exe --capture E:\captures\compact.png startup 1 900 620

# Finite native launch, idle, settings, hidden and restore test with render and CPU measurements.
./dist/StartupManager-v0.4.3.exe --verify-rendering E:\captures\rendering.json

# Optionally save the presented launch frames and their timing to a fresh directory.
./dist/StartupManager-v0.4.3.exe --verify-rendering E:\captures\recording.json E:\captures\launch-frames

# Explicit OS integration test: one disposable scheduled task, with no triggers.
cargo test native_task_enable_undo_delete_restore_and_conflict_check -- --ignored
```

Append a language code (`en`, `ru`, `fr`, `de`, `es`, `it`) and theme (`dark`, `light`) after the dimensions to render a localized state, for example `--capture E:\captures\settings-fr.png settings 1 1120 760 fr light`. These arguments affect only the isolated capture, never saved preferences.

Capture the launch sequence at three points with `splash-opening`, `splash` and `splash-handoff`. Other screens are `startup`, `selected`, `many` (500 rows), `settings`, `empty`, `error` and `history`. Optional arguments are scale, logical width and logical height. PNG sidecars record the version, dimensions, scale, frame count, visible-row geometry, resolved icon count and capture scope.

To measure the ordinary executable entry point, set `LOCALAPPDATA` to a disposable profile for the test process and `STARTUP_MANAGER_LAUNCH_REPORT` to an absolute JSON path, then run the executable with no arguments. The process records frame counts and visible splash duration and exits after 12 seconds. Optionally add `STARTUP_MANAGER_LAUNCH_FRAMES` with a fresh absolute directory to save the presented client frames. Frame recording uses example startup entries and disables updates and mutations. It still uses the saved splash preference and Windows animation setting.

## Scope

This version covers conventional registry/folder startup, sign-in/boot tasks and Win32 services. It does not inventory every Windows persistence mechanism, packaged-app StartupTasks, drivers, shell extensions or browser add-ons. It does not classify software as malware or predict startup impact.

Service deletion is unavailable. Removing password-backed tasks is refused because their passwords cannot be backed up; disable them instead. Startup folders are non-recursive, and directories, symlinks/reparse points and files larger than 16 MiB are left unchanged with an explanation. Windows policy, protected tasks and read-only executable locations can prevent an operation or update. Recovery comparisons are conservative checks, not a transaction lock against every other system tool.

## License

GPLv3. See [LICENSE](LICENSE). Dependency attribution is in [THIRD_PARTY_NOTICES.txt](THIRD_PARTY_NOTICES.txt).
