# Scaffold 0.1.0 verification

Checked on Windows x64, 2026-11-29. This is a development scaffold, not a release.

## Baseline and scope

- Original input: `ClipboardPlugin-starter-0.1.0.zip`.
- Host: AppShelf main `ea7bd499a08ca3f9cfebed2c66d7d5c27c9c00d5`, API v1.
- Plan: the host ROADMAP section “ClipboardPlugin — согласованный план (29.11.2026)”.
- C# / WPF / .NET 8; version 0.1.0; license GPL-3.0-only.
- No direct NuGet dependencies, clipboard capture, SQLite, PIN, global hotkeys, telemetry or network calls. No changes to the AppShelf core.

## Confirmed starter defects and corrections

1. Default self-contained WPF publish exceeds the host's **128 MiB unpacked** limit: original build fails before packaging. Default to framework-dependent publishing; require .NET 8 Desktop Runtime x64. Keep size checks, do not relax host limits.
2. Windows PowerShell 5.1 `Compress-Archive` produces `bin\...` entry names: the real host installer rejects the original package as an unsafe path. Create ZIP entries with forward slashes using `ZipArchive`; the corrected package installs through `PluginPackageStore`.
3. The smoke test inherits a BOM-emitting stdin writer from a UTF-8/BOM parent and fails with `Unexpected EOF` on hello. Temporarily use BOM-less UTF-8 at process creation, then restore the parent encoding. Exercise that reproduction in CI; bound IPC reads to five seconds.

Also clarify GPL-3.0-only in project metadata/README, include the license in the binary package, extend ignore rules for secrets/logs/packages and replace the weak “not English” Russian assertion with the exact expected label. No product features added.

## Automated checks

- `Build.ps1`: framework-dependent Release win-x64 package, validated by the actual pinned host installer.
- `tests/ProtocolSmoke.ps1 -Utf8ParentInput`: RU/EN hello, exact localized command labels, ping, unsupported background, cooperative shutdown and clean exit. Negative cases: EOF, zero/oversized/truncated frames, wrong API, nonpositive IDs, duplicate properties, request before hello.
- `tests/HostRuntime.ps1`: real pinned `PluginPackageStore`, `PluginRuntime` and protocol sources compiled unchanged into a temporary harness. Trust denial, disabled installation, explicit enablement without background start, actual WPF history/settings windows and localized content/buttons, minimized-window restore, repeated activation, close/reopen, health ping, disable/process exit, reenable, host runtime disposal/process exit, no plugin-created data files and uninstall. Separate disposable profiles for RU and EN.
- GitHub Actions builds and runs both suites on Windows, then uploads only `.asplugin`. Read-only repository permissions, pinned host commit, no release/tag job.

## Limits

- The host-runtime harness is not a full interactive AppShelf UI acceptance test. File picker, trust-dialog presentation, menu navigation, visual layout, taskbar, multi-monitor and physical input are not certified.
- Normal host shutdown is represented by the same runtime disposal path; abrupt host termination is not tested here.
- No real clipboard data is read or written, and no existing AppShelf profile is used.
- Framework-dependent package needs the .NET 8 Desktop Runtime x64. Self-contained WPF remains over the API v1 package limit.
- Original source has compiler warning CS4014 for intentionally queued dispatcher shutdown; compilation succeeds. It is not treated as a confirmed runtime defect.
- Monitoring, storage, PIN and all subsequent ROADMAP stages remain unimplemented and require separate approval.
