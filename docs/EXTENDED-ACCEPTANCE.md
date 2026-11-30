# Extended safe acceptance — ClipboardPlugin 0.4.0

## Scope and safety

Base: `origin/feature/quick-access-0.4.0`,
`f2b46c53541c09ddc28d7a4bf33ad1c5b2729969`. Test changes only; production sources,
manifest, build and CI are unchanged. Historical `ACCEPTANCE-0.2.0.md` is retained only in
`archive/clipboard-0.2.0-local-acceptance`, commit `9b0cbc3`.

All new fixtures are artificial and disposable. No clipboard API, recording activation,
keyboard synthesis or real user clipboard is used. Test profiles seed `quick-hotkey.txt`
with `0`, disabling global shortcut registration. No production data/profile is touched.

## Preserved scenarios

| Suite | Scenarios |
| --- | --- |
| StorageAcceptance | 5001 sequential real Save calls; exact oldest eviction; 30-day boundary/+1 ms; pinned count/payload overflow; actual 240-MiB payload workload; sampled database/journal budget; configured 248-MiB SQLite cap; bounded BUSY/LOCKED; injected FULL/write ABORT; payload preservation, recovery, reopen and integrity_check |
| Synthetic fixtures | Current v2 and real legacy v1 table; fresh sentinel, expired pinned and expired unpinned entries; read-only verifier checks exact payload/hash/size/source/pinned and metadata; startup must migrate/prune to two survivors |
| HostRuntime | Real pinned AppShelf installer/runtime, RU/EN, empty and both seeded schemas; inventory-only backup before and after runtime; explicit recording-off status after startup/restart; exact logical history survivors; validated placement files |
| ProtocolSmoke | Both locales and process restart; optional fixtures; allowed response and nested command fields; no known synthetic history content in responses; empty stderr; no unexpected files; eight malformed/EOF cases |
| ProtocolAssertions | Six in-memory controls: accepted normal responses; rejected unexpected top-level/nested fields and synthetic content in otherwise allowed fields |
| IdleResources | Separate recording-off diagnostic, four-second warmup, per-second bounded ping, sampled peak private/working bytes, one-core/machine CPU and maximum ping latency; closed windows/settings open |

This deliberately checks logical contents, not byte-identical SQLite files: v1 migration
and expired-unpinned cleanup while recording is off are expected behavior.

## Reproduction

Use .NET SDK 8 and Windows PowerShell 5.1 (`-STA` for HostRuntime). Build tests before
using fixture verification. Extract the built `.asplugin` (ZIP) into a new temporary
directory. Export the unchanged host files PluginProtocol.cs, PluginPackages.cs and
PluginRuntime.cs from AppShelf commit `ea7bd499a08ca3f9cfebed2c66d7d5c27c9c00d5`.
Do not substitute a moving host checkout.

```powershell
dotnet run --project tests/HistoryTests/HistoryTests.csproj -c Release
dotnet run --project tests/StorageAcceptance/StorageAcceptance.csproj -c Release
.\tests\ProtocolAssertions.ps1
.\Build.ps1

# Each destination must not exist.
dotnet tests/StorageAcceptance/bin/Release/net8.0/StorageAcceptance.dll --fixture <new-v2-directory>
dotnet tests/StorageAcceptance/bin/Release/net8.0/StorageAcceptance.dll --legacy-fixture <new-v1-directory>

# Run each harness without SeedDatabase, then with each fixture.
.\tests\ProtocolSmoke.ps1 -Exe <extracted>\bin\ClipboardPlugin.exe -Utf8ParentInput
.\tests\ProtocolSmoke.ps1 -Exe <extracted>\bin\ClipboardPlugin.exe -Utf8ParentInput -SeedDatabase <fixture>\history.sqlite3
powershell -NoProfile -STA -File tests\HostRuntime.ps1 -HostSourceDirectory <pinned-host-sources>
powershell -NoProfile -STA -File tests\HostRuntime.ps1 -HostSourceDirectory <pinned-host-sources> -SeedDatabase <fixture>\history.sqlite3
.\tests\IdleResources.ps1 -Exe <extracted>\bin\ClipboardPlugin.exe -Seconds 15
.\tests\IdleResources.ps1 -Exe <extracted>\bin\ClipboardPlugin.exe -Seconds 15 -OpenSettings
git diff --check
```

Fixtures are verified before use, copied to generated profiles, and never opened in-place
by the plugin. After a successful protocol run its temporary profiles are removed;
failure profiles may remain for diagnosis. Host/resource profiles use finally cleanup.

## Windows results — 2026-11-30

Executed with .NET SDK 8.0.428; actual host harness uses the pinned 2.26.0 sources above.
The full AppShelf application was not launched.

- Release win-x64 package built successfully, no compiler warnings/errors reported.
  SHA-256: `D80D3187A28D23671D0A102217CD62E3642A3986D118835377C0DD8B3B8FF535`.
- Existing HistoryTests: 25 PASS assertions.
- Final StorageAcceptance: **517 PASS assertions**, including rollback after eviction
  and retention pruning have already run, source/time/flag preservation and reopen.
- ProtocolAssertions: all six in-memory positive/negative controls passed.
- ProtocolSmoke: PASS for empty/v1/v2, RU/EN, two process lifetimes each (12 total);
  eight malformed/EOF cases per invocation (24 total). Empty stderr, allowed IPC fields,
  synthetic content checks and expected files passed.
- HostRuntime: PASS for empty/v1/v2 in RU/EN (six cases), including reenable/restart,
  recording-off status, backup exclusion, schema/retention survivors and placement.
- Final storage workload sampled peak database+journal: **252,054,080 bytes**.
- PowerShell parsing and `git diff --check` passed. New files were checked separately
  because ordinary git diff does not include untracked additions.
- Resource diagnostics passed lifecycle/file/stderr checks; performance has no specified
  acceptance threshold. Both runs use 8 logical processors and 15 health pings:

| Metric | Windows closed | Settings open |
| --- | ---: | ---: |
| Sample seconds, after 4-second warmup | 15.314 | 15.222 |
| CPU seconds | 0.281250 | 1.265625 |
| CPU %, one logical core | 1.8366 | 8.3146 |
| CPU %, whole machine | 0.2296 | 1.0393 |
| Maximum sampled private bytes | 37,072,896 | 66,539,520 |
| Maximum sampled working set bytes | 71,577,600 | 130,965,504 |
| Maximum ping roundtrip ms | 15.364 | 9.274 |

No product defect was observed in these executed scenarios. Resource values are
short recording-off diagnostics with ping load, not evidence of a regression against
older measurements made with a different version/method.

## Limits

- FULL is injected through the actual connection's max_page_count, not by filling a disk.
  The test-only reflection dependency is explicitly limited to C# HistoryStore.
- The 512-MiB assertion samples files every ~2 ms during one workload, not every possible
  peak or filesystem condition. Metadata can consume space outside SUM(payload bytes).
- Empty stderr is asserted for protocol and resource subprocesses. HostRuntime itself
  cannot inspect private runtime stderr; it verifies backup and recording/UI lifecycle.
- IPC checks cover the exercised methods and known synthetic values; they are not proof
  of absence of every possible encoding/covert channel or active-capture error leakage.
- No native desktop capture/stress/benchmark suite is run here: those activate recording
  and require a disposable desktop. No full AppShelf UI, ZIP-backup, physical disk quota,
  forced crash or long-term leak acceptance is claimed.

Future parity requirements: [Rust acceptance checklist](RUST-ACCEPTANCE-CHECKLIST.md).
