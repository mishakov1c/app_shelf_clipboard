# ClipboardPlugin — development 0.4.0

Not a release. Clipboard history has a full manager window with search, format filters, pinned/favorite records, deletion and explicit clear actions, plus a resizable/hideable preview. **Recording is off after every process start**; open plugin settings and enable test recording explicitly. Do not use real work/password data or a real AppShelf profile for testing. No PIN protection, encryption, paste or hotkeys yet. No public release until the agreed privacy and PIN requirements pass regression.

- Windows 10/11 x64; .NET 8 SDK to build, .NET 8 Desktop Runtime x64 to run. Framework-dependent publish remains the default.
- Build: `powershell -NoProfile -ExecutionPolicy Bypass -File Build.ps1`. Output `artifacts/ClipboardPlugin-0.4.0.asplugin`.
- API v1: hello, ping, startBackground, invoke, settings, shutdown; background capability only initializes an inactive monitor. AppShelf locale selects RU/EN. No history sent over IPC or included in backups.
- Storage: `history.sqlite3` in host-selected plugin data directory. Unencrypted. Unicode, HTML, RTF, raw PNG/DIB/DIBV5 and file paths stored as opaque parts, one snapshot per capture. No HTML execution or file content reads; image decoding is limited to explicit local preview.
- Source is clipboard owner's process name (best effort); unknown owner and known password managers skipped, custom EXE exclusions apply to owner and foreground process. Windows exclusion markers and common ignore markers checked before payload reads; malformed flags are skipped conservatively. These rules are not a guarantee that all secrets can be detected.
- Dedicated STA listener, bounded retry on a busy clipboard, sequence checks, no capture of pre-existing contents, no network calls or contents in logs. Coalesced or delayed-rendering events may be skipped intentionally.
- SHA-256 canonical multi-format deduplication; 5,000 records, 30-day retention for unpinned records, 20 MiB per snapshot. 512 MiB disk budget: conservatively reserve space for the rollback journal; cap main SQLite database at 248 MiB and logical payload at 240 MiB in this development version. Database/journal overhead and actual quota behavior need Windows validation. Full storage stops recording rather than discarding pinned records. Pin and favorite flags are managed in the history window.
- Extra EXE exclusions survive closing/reopening settings within the process; recording consent and exclusions remain session-only. Retention runs at initialization and hourly even when recording is off. Stop is asynchronous; one already committing snapshot may finish before the status becomes off. On shutdown recording stops; background worker cannot keep the process alive.

## Tests

```powershell
dotnet run --project tests/HistoryTests/HistoryTests.csproj -c Release
.\tests\ProtocolSmoke.ps1 -Exe <extracted>\bin\ClipboardPlugin.exe -Utf8ParentInput
powershell -NoProfile -STA -File tests\HostRuntime.ps1 -HostSourceDirectory <AppShelf-source>
```

CI runs synthetic storage/migration tests, pinned host lifecycle tests and an active clipboard/manager integration suite on ephemeral GitHub-hosted Windows runners. The desktop suite refuses to run on a normal workstation. The 0.2.0 capture suite passed 36 checks in two independent runs; raw DIB was not independently exercised because Windows synthesized DIBV5. Real disk exhaustion and active capture in the complete host UI remain unverified.

[AppShelf API](https://github.com/mishakov1c/app_shelf/blob/main/docs/plugin-architecture.md) · [ROADMAP](https://github.com/mishakov1c/app_shelf/blob/main/ROADMAP.md)

## License

GPL-3.0-only. See [LICENSE](LICENSE). Added Microsoft.Data.Sqlite 8.0.28 and its transitive SQLite native dependencies; their own licenses apply. Review redistribution notices and dependency security before a public release. [Previous scaffold verification](docs/VERIFICATION.md).

## Manager preview and schema

Schema v2 is not readable by 0.2.0; downgrading requires restoring a compatible backup, not deleting or silently rewriting the database. Schema v2 migrates v1 transactionally, preserving digests, original payloads and pinned state. Favorite is a separate flag; it does not override retention. Summary metadata is bounded. Search examines text, file paths and raw HTML/RTF without executing or loading external resources. Preview is format-selectable: plain selectable text, raw HTML/RTF source, file paths and PNG/common uncompressed 24/32-bit DIB images (16 million pixel ceiling). Unsupported image layouts remain stored; preview can be unavailable. Explicit PNG export is available. Clear unpinned preserves pinned items; clear all requires confirmation. Manager and settings window normal bounds are restored when valid for the current desktop. The manager uses virtualized compact rows with content/source and pin/favorite marks; image thumbnails are loaded on demand and cached in memory only. Groups, formatted HTML/RTF rendering, compact access and hotkeys are deferred. No automatic clipboard paste is performed.

Manager also exposes recording start/stop using the same session exclusions as Settings. Clear actions are in the History menu and still require confirmation. Dark controls and a multi-size embedded clipboard icon are shared by both windows. CI includes a synthetic 5000-entry stress profile (retention while recording is off, full-text/empty searches and rapid image selection). The stress report records elapsed times and sampled private memory; it is not a long-duration memory leak test.

## Preview distribution

The manifest declares the GitHub release source. Install a `.asplugin` from [Releases](https://github.com/mishakov1c/app_shelf_clipboard/releases), or check for updates in AppShelf with plugin prereleases enabled. Preview publication requires an explicitly approved `release-preview: ClipboardPlugin X.Y.Z` commit on main and successful Windows CI; ordinary commits never publish. No stable publication workflow is enabled yet.


0.4.0 increment 1: global Ctrl+Shift+V (alternatives Ctrl+Shift+B/J/H or disabled) and compact search/list. Conflict retains the previously registered shortcut. Settings are persisted only on explicit Apply; capture consent remains session-only. Clipboard writes and automatic paste are not implemented in this increment.
