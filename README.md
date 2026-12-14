# ClipboardPlugin

Local clipboard history manager for [AppShelf](https://github.com/mishakov1c/app_shelf) on Windows x64. Rust + Iced (software renderer), SQLite bundled; no .NET/WPF dependency for the plugin itself.

**Accepted stable release:** [0.5.6](https://github.com/mishakov1c/app_shelf_clipboard/releases/tag/v0.5.6), text preview rendering fix. Historical C# source and package remain at [v0.3.0](https://github.com/mishakov1c/app_shelf_clipboard/tree/v0.3.0); the separate Rust experiment remains at [rust-preview-v0.1.1](https://github.com/mishakov1c/app_shelf_clipboard/tree/rust-preview-v0.1.1). Old implementations are not built by the canonical workflow.

## Screenshots

Recording settings and session diagnostics in [0.5.9](https://github.com/mishakov1c/app_shelf_clipboard/releases/tag/v0.5.9). These screenshots use the Russian interface in an isolated Windows test session. The shortcuts shown are examples, not defaults.

<p align="center">
  <a href="docs/screenshots/settings.png"><img src="docs/screenshots/settings.png" width="48%" alt="Clipboard settings with shortcuts for quick access and history, a recording toggle and application exclusions"></a>
  <a href="docs/screenshots/diagnostics.png"><img src="docs/screenshots/diagnostics.png" width="48%" alt="Session counters for saved, repeated and excluded items, without clipboard contents"></a>
</p>

## Install / update

Download the `.asplugin` package from [GitHub Releases](https://github.com/mishakov1c/app_shelf_clipboard/releases) or use AppShelf **Updates → Plugins → Details** for the installed canonical plugin (enable plugin previews for background preview checks). The canonical ID is `mishakov1c.clipboard`; update source is this repository, releases use numeric tags such as `v0.5.2`. Installation is manual and requires trust. Enabling the plugin starts recording. Use **Pause recording** / **Resume recording** in settings. A manual pause is preserved across restarts. Add the Clipboard indicator from the plugin manager or bottom panel; it displays only the recording, paused or error state beside its title, and opens history when clicked. Ctrl+Shift+H opens the full history; Ctrl+Shift+V opens quick access with image thumbnails and the selected image preview. Both shortcuts can be changed or disabled independently in settings, and defaults are registered only if available. Enter / Shift+Enter paste rich / plain text, Ctrl+C copies, arrows select, Escape closes. Preview uses original image dimensions; a separate viewer provides Fit / 100%, zoom and pan.

If upgrading from the separate experiment, disable **Clipboard Rust Preview** and install the canonical package once; its data stays separate. Do not uninstall or delete old data if you want to retain it. No automatic migration from either experimental Rust or C#. Legacy C# `history.sqlite3` is not modified; the canonical Rust file is `history.sqlite`.

## Features and limits

- Local text, HTML, RTF, PNG, common DIB/DIBV5 and file path snapshots; dedup, retention, search, pin/favorite, selected-format preview, explicit PNG export and manual copy.
- Rounded dark-only UI, language follows AppShelf (Russian/English). Quick access via configurable global hotkey.
- Text preview fills the pane and wraps long lines. More actions toggles a persisted monospace font without altering stored content. Version 0.5.6 expands tabs to four-character stops and normalizes line endings for display only; advanced shaping supports Unicode text.
- Only verified built-in Windows RDP owners may override the two explicit deny DWORDs (history and cloud); storage remains local. Other exclusions and privacy markers, including malformed or unreadable flags, remain enforced. The remote origin of the flags cannot be distinguished; do not record secrets. Unknown owners get bounded retries and remain blocked if unresolved.
- Session diagnostics show terminal outcomes and bounded retry/recovery counters. Clipboard changes during capture are retried from a fresh validated snapshot; overwritten clips cannot be recovered.
- Explicit enablement, owner and foreground executable exclusions, privacy flags, bounded data and transactional SQLite storage. History is **unencrypted**. Do not copy credentials or secrets while recording. No PIN or plugin-data backup yet. Quick-access paste restores the original verified window/field and sends the normal Ctrl+V shortcut, with copy-only fallback. Windows focus/input is not atomic; delivery to arbitrary applications requires manual acceptance. Diagnostic EXE basenames and fixed marker names are held only in session memory; no paths or clipboard data are logged.

## Build and verification

Windows x64 with Rust stable and PowerShell:

```powershell
.\Build.ps1
```

Produces `artifacts/ClipboardPlugin-0.5.6.asplugin`. Normal development is CI-first: only targeted local checks; do not repeatedly build packages for manual installation. The root manifest is the release source. Rust source, synthetic Windows tests and build lockfile are in `rust/`. CI runs the full acceptance suite, native package audit and pinned AppShelf upgrade/reinstall tests. An explicit `release-beta: ClipboardPlugin 0.5.6` commit pushed by the user on `feature/**` or `fix/**` may publish the exact tested package with SHA-256 as a GitHub Pre-release, never stable or latest. Plugin versions remain numeric X.Y.Z; subsequent previews increment the version. Stable promotion requires explicit user approval and verification of the already tested package; no rebuild or retag. Real workstation acceptance: text preview 0.5.6, RDP 0.5.5, preview width/wrapping/font 0.5.4, screenshot capture and OpenCode image paste 0.5.3 passed. Long-running resource acceptance deferred; history remains unencrypted, PIN not implemented.

See [roadmap](ROADMAP.md). GPL-3.0-only, see [LICENSE](LICENSE).
