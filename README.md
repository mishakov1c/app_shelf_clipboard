# ClipboardPlugin — development 0.2.0

Not a release. Clipboard history is implemented at the capture and storage layer. **Recording is off after every process start**; open plugin settings and enable test recording explicitly. Do not use real work/password data or a real AppShelf profile for testing. No PIN protection, encryption, history browsing, paste or hotkeys yet. No public release until the agreed privacy and PIN requirements pass regression.

- Windows 10/11 x64; .NET 8 SDK to build, .NET 8 Desktop Runtime x64 to run. Framework-dependent publish remains the default.
- Build: `powershell -NoProfile -ExecutionPolicy Bypass -File Build.ps1`. Output `artifacts/ClipboardPlugin-0.2.0.asplugin`.
- API v1: hello, ping, startBackground, invoke, settings, shutdown; background capability only initializes an inactive monitor. AppShelf locale selects RU/EN. No history sent over IPC or included in backups.
- Storage: `history.sqlite3` in host-selected plugin data directory. Unencrypted. Unicode, HTML, RTF, raw PNG/DIB/DIBV5 and file paths stored as opaque parts, one snapshot per capture. No HTML execution, image decoding or file content reads.
- Source is clipboard owner's process name (best effort); unknown owner and known password managers skipped, custom EXE exclusions apply to owner and foreground process. Windows exclusion markers and common ignore markers checked before payload reads; malformed flags are skipped conservatively. These rules are not a guarantee that all secrets can be detected.
- Dedicated STA listener, bounded retry on a busy clipboard, sequence checks, no capture of pre-existing contents, no network calls or contents in logs. Coalesced or delayed-rendering events may be skipped intentionally.
- SHA-256 canonical multi-format deduplication; 5,000 records, 30-day retention for unpinned records, 20 MiB per snapshot. 512 MiB disk budget: conservatively reserve space for the rollback journal; cap main SQLite database at 248 MiB and logical payload at 240 MiB in this development version. Database/journal overhead and actual quota behavior need Windows validation. Full storage stops recording rather than discarding pinned records. Pin UI is not implemented.
- Temporary extra EXE exclusions and consent are session-only. Stop is asynchronous; one already committing snapshot may finish before the status becomes off. On shutdown recording stops; background worker cannot keep the process alive.

## Tests

```powershell
dotnet run --project tests/HistoryTests/HistoryTests.csproj -c Release
.\tests\ProtocolSmoke.ps1 -Exe <extracted>\bin\ClipboardPlugin.exe -Utf8ParentInput
powershell -NoProfile -STA -File tests\HostRuntime.ps1 -HostSourceDirectory <AppShelf-source>
```

CI runs synthetic storage tests and the real pinned host installer/lifecycle tests with capture disabled. It does not manipulate the Windows clipboard. Native format reading, exclusion markers in actual clipboard data, busy/retry, delayed rendering, disk quota, stop and restart require a separate isolated Windows interactive acceptance (disposable VM/session; synthetic data only).

[AppShelf API](https://github.com/mishakov1c/app_shelf/blob/main/docs/plugin-architecture.md) · [ROADMAP](https://github.com/mishakov1c/app_shelf/blob/main/ROADMAP.md)

## License

GPL-3.0-only. See [LICENSE](LICENSE). Added Microsoft.Data.Sqlite 8.0.28 and its transitive SQLite native dependencies; their own licenses apply. Review redistribution notices and dependency security before a public release. [Previous scaffold verification](docs/VERIFICATION.md).
