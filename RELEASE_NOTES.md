# Startup Manager 0.4.3

See the [0.4.3 release notes](release/notes/0.4.3.md) for the refined handoff from the launch animation to the startup table.

## Startup Manager 0.4.2

See the [0.4.2 release notes](release/notes/0.4.2.md) for restored window placement and themed startup.

## Startup Manager 0.4.1

See the [0.4.1 release notes](release/notes/0.4.1.md) for the animated startup queue and its transition into the inventory.

## Startup Manager 0.4.0

See the [0.4.0 release notes](release/notes/0.4.0.md) for the animated launch scene, skip controls and Windows reduced-motion support.

## Startup Manager 0.3.1

See the [0.3.1 release notes](release/notes/0.3.1.md) for the new splash screen preference.

## Startup Manager 0.3.0

See the [0.3.0 release notes](release/notes/0.3.0.md) for the first-scan loading screen, refreshed application icon, and relaunch fixes.

## Startup Manager 0.2.0

Interface localization and a light appearance, with existing settings and recovery data preserved. Changes are compared with the local 0.1.2 source baseline.

## Added

- Choose English, Russian, French, German, Spanish or Italian in Settings. Navigation, startup lists, filters, recovery history, confirmations, the executable picker and update controls follow the saved language immediately.
- Switch between Light and Dark in the same Appearance section. Both palettes cover lists, details, dialogs, controls and status messages.
- Use translated source and scope names when searching startup entries.

## Improved

- Save language/theme automatically while preserving existing startup-update preferences and backup data. Unknown future preference values fall back safely.
- Give translated row actions, columns, detail controls and toolbar controls enough space without losing compact list capacity or virtualization.
- Keep the selected appearance when Windows reports an opposite system theme.
- Add isolated capture language/theme arguments for verifying the actual application without touching normal preferences.

## Verification and download

Use **StartupManager-v0.2.0.exe** for Windows 10/11 x64. Settings and recovery backups remain in `%LOCALAPPDATA%\StartupManager`. Detailed OS errors and downloaded release notes retain their source language. Native file dialog system buttons follow Windows’ language and appearance.

Verification records are in `docs/VERIFICATION-v0.2.0.md`. Automated checks cover translation parameters, preference migration, all six languages in both themes, compact list capacity and the existing recovery/render scheduling regressions. Online update installation, real service changes and manual native keyboard/file-dialog interaction remain outside this verification.

---

# Startup Manager 0.1.2

A quieter startup list, following the compact 0.1.1 layout.

## Improved

- Replace repeated Enabled/Disabled cell text with distinct checked-circle and minus-circle icons. State tooltips and accessible row labels retain the full meaning.
- Narrow the state column to give application names more room.
- Make row Enable/Disable actions flat text controls with no background or border at rest. Keep the full click area, hover underline, keyboard focus outline and application-specific accessibility label.
- Preserve row selection, 13-row compact capacity and virtualized large lists.

All four UI component regressions and strict Clippy pass. Current production screenshots and a bounded CPU/GDI rendering diagnostic verify the packaged build; backend behavior is unchanged. Use **StartupManager-v0.1.2.exe** for Windows x64, closing any older running version first. Sources and release assets remain local; this is not a newly published GitHub release.

---

# Startup Manager 0.1.1

A compact interface focused on the startup list. Changes are verified against the initial local 0.1.0 build; neither version has been published to GitHub in this workspace.

## Improved

- Replace the sidebar, oversized branding and hero heading with a small navigation strip.
- Use 36-pixel single-line rows with aligned application, source, scope and state columns. The 13-entry example fits at 900 × 620; all 13 also fit with details open at 1120 × 760.
- Put Enable/Disable in every row and show command/location, copy and removal only for the selected entry.
- Replace letter placeholders with actual Windows executable/shortcut icons, loaded on a cached worker. Unavailable files use the standard application icon.
- Use neutral gray surfaces and restrained blue-gray focus/selection, including a matching application icon. Remove green interface accents.
- Keep ordinary refresh success messages out of the startup view; move location notices into a compact toolbar action.
- Virtualize long lists and avoid cloning every entry's task XML on pointer/scroll updates. A 500-entry regression lays out only visible rows.
- Preserve backups, recovery, task/service confirmations, settings and the shared updater.

## Verification and download

Eighteen automated tests pass, including real native icon extraction, compact geometry at both window sizes, row selection and inline action dispatch. The opt-in scheduled-task mutation test was not repeated for these UI-only changes. Real application PNGs, packaged icons and a bounded CPU/GDI idle/hidden/restore diagnostic accompany the build. See docs/VERIFICATION.md for measurements and remaining interaction/update limitations.

Use **StartupManager-v0.1.1.exe** for Windows 10/11 x64. Close a running older version before opening this build so the existing single-instance lock does not reactivate the old interface. Existing settings and recovery data are preserved. SHA256SUMS.txt describes the current executable; older local EXEs are not assets for this version.

---

# Startup Manager 0.1.0

First portable Windows x64 release of Startup Manager.

## Added

- Review user/all-user registry startup entries, Startup folders, sign-in/boot scheduled tasks and automatic/disabled services.
- Search names, commands, locations and scope; filter by enabled state and inspect the original startup command before making a change.
- Disable, enable and remove supported startup entries, with flushed local backups and a recovery history. Restoration refuses changed state, corrupt files and conflicting destinations.
- Add an executable to current-user startup using the Windows file picker, and export a local startup report.
- Detect conventional Windows startup-approval markers, preserving reversible management of entries disabled by Windows.
- Integrate rust-auto-updator for background startup checks, a persistent opt-out, manual checks, progress and user-initiated installation.
- CPU-rendered desktop interface with GDI presentation, retained bitmaps and an event loop that sleeps when no update is needed.

## Download and scope

Use **StartupManager-v0.1.0.exe** on Windows 10/11 x64. No installer or Rust runtime is required. **SHA256SUMS.txt** verifies the exact executable. Settings and recovery backups remain under `%LOCALAPPDATA%\StartupManager`.

Administrator rights are required for some protected/all-user changes. Running applications and services are not stopped. Services can be disabled and restored but cannot be deleted. Password-backed scheduled tasks can be disabled but are not removed. Unsupported startup mechanisms, reparse points and oversized startup files are left unchanged.

Local verification covers 13 automated regressions, an explicit native scheduled-task round trip, real read-only inventory, real production screenshots, packaged icon loading and a finite optimized native rendering diagnostic. Real service-mode mutation, interactive keyboard/file-picker traversal and online update installation are not certified. The first repository/release must be published before automatic release discovery can succeed.
