# ClipboardPlugin — development scaffold

**Not a release.** Version 0.1.0 is an initial source scaffold for AppShelf API v1, not a working clipboard manager. No clipboard monitoring, history, hotkeys, PIN, encryption or storage are implemented. The plugin advertises only command/window/settings, so no background capture starts. It must not be distributed as 1.0.0.

- Windows 10/11 x64; .NET 8 SDK to build and **.NET 8 Desktop Runtime x64** to run. Framework-dependent publish is the default: self-contained WPF output exceeds API v1's 128 MiB unpacked package limit.
- `powershell -NoProfile -ExecutionPolicy Bypass -File Build.ps1`
- `artifacts/ClipboardPlugin-0.1.0.asplugin`: install in an isolated AppShelf test profile, explicitly enable, open history and settings, close/reopen, disable, test host shutdown. Check the English and Russian handshake. Do not use a real clipboard history or user profile for testing.
- API: [AppShelf plugin architecture](https://github.com/mishakov1c/app_shelf/blob/main/docs/plugin-architecture.md). The scaffold implements binary framing, hello, ping, invoke, settings, shutdown and EOF handling. No unsolicited messages, arbitrary host execution or data exposure.
- Agreed roadmap: [ClipboardPlugin](https://github.com/mishakov1c/app_shelf/blob/main/ROADMAP.md#clipboardplugin--согласованный-план-29112026).

## License

GPL-3.0-only. See [LICENSE](LICENSE). There are no third-party NuGet package dependencies; WPF and System.Text.Json come from .NET 8. The .NET runtime is not bundled.

## Verification

After building, extract the ZIP-format `.asplugin` into a temporary directory and run:

```powershell
.\tests\ProtocolSmoke.ps1 -Exe <extracted>\bin\ClipboardPlugin.exe -Utf8ParentInput
powershell -NoProfile -STA -File tests\HostRuntime.ps1 -HostSourceDirectory <AppShelf-source>
```

Host compatibility is pinned in CI to AppShelf `ea7bd499a08ca3f9cfebed2c66d7d5c27c9c00d5` (API v1 with RU/EN). Tests install into disposable profiles, exercise actual plugin windows and shutdown through the real host runtime. They do not start the full AppShelf application or read/write the Windows clipboard. See [verification report](docs/VERIFICATION.md) for coverage and limits.

CI builds, tests and uploads a development package only; it never publishes a GitHub Release.

## Next stage (not authorized by this scaffold)

Monitoring and SQLite storage require separate approval, including exclusion markers, limits, deduplication, and tests with synthetic data. Add background capability only when the monitoring lifecycle is implemented. No history in host backups. No public release until the agreed privacy and PIN lock requirements pass regression.
