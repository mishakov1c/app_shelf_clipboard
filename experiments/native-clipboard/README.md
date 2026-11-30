# Native clipboard experiment — 29 November 2026

Research branch only. No `.asplugin`, release, production code migration or change to the current AppShelf API. Both native probes refuse to start outside ephemeral GitHub-hosted Windows. They recognize only synthetic ASCII clipboard fixtures from the benchmark writer PID and store them in disposable databases.

## What is compared

- Rust (1.85.1, optimized x64 MSVC, direct Win32 FFI) and C# (.NET 8 Native AOT, x64, P/Invoke) use identical Win32 window/listener behavior, the OS winsqlite3 library, the same text-only schema and the same fixture set. Both use an independent native window with an ordinary read-only edit control, not WPF. Each has a small laboratory-only stdin command protocol, not production AppShelf IPC.
- The actual ClipboardPlugin 0.3.0 WPF implementation is measured on the same runner using its existing hosted desktop harness. It includes the production runtime/IPC, privacy policy, richer storage and UI, thumbnails and other functionality. The WPF workload is a reference, NOT an equal-feature benchmark. Search times in particular are not directly comparable (SQL instr vs full payload search and UI Automation). Native probes do not implement HTML/RTF, file paths, images, real search UI, hotkeys, PIN, full retention, backup or paste.

The matched native test checks explicit opt-in, actual Win32 clipboard notifications for 12 writes, stop, 5000 synthetic rows, search hit/miss/all, window open/close and clean shutdown. For each state settle four seconds, then sample 12 seconds; report working set, private bytes and CPU percent of one logical core. Startup measures process start to ready, not installed host start. No memory trimming or forced GC. EXE size is not the full package footprint. Native results are initial feasibility evidence only; do not decide on a rewrite before equivalent functionality and long-running measurements.

Targets (hypotheses, not guarantees): ~20 MiB background, ~50 MiB window; near-zero idle CPU. Compare private bytes separately from working set. Keep the 0.4.0 development branch independent.

Run only through experimental workflow; no production releases are triggered.

## Stage 2 — Rust mixed-media research

Separate executable `rust/stage2.rs` and `MeasureStage2.ps1`; stage 1 stays unchanged. The new job writes only synthetic 320x240 24-bit CF_DIB images and wide CF_HDROP lists (two nonexistent fixture paths each) from the owned writer process. The probe validates the fixture bytes, persists BLOBs with type metadata, and never opens a listed file. It displays a native paged ListBox, text details, and a 128x96 nearest-neighbor GDI thumbnail; selection works via commands and Win32 selection notifications. The harness verifies exact stored payloads, database reopening, two pages of 100 entries, 20 open/close cycles, and 180 seconds of idle recording after a mixed 5000-row workload. The idle duration can be increased up to 1800 seconds by parameter, subject to workflow timeout. This is a limited preliminary UI, not the final clipboard manager.

Stage 2 is Rust-only; it is not an equal-feature Rust versus AOT comparison. Stage 1 is still run as a separate job. No real user clipboard, arbitrary image parsing, file access, HTML/RTF, release, or production installation. Thumbnail attachment is tested programmatically, not visual quality. A three-minute idle sample is not proof of long-term stability.

### Host integration boundary

The production manifest is API version 1. `src/Protocol.cs` uses a four-byte little-endian length followed by UTF-8 JSON (1..65536 bytes), bounded JSON depth and duplicate-field rejection. `tests/ProtocolSmoke.ps1` expects hello (plugin ID/version, locale, dataDirectory), ping, startBackground (no recording/data creation by default), rejection of duplicate start, shutdown, and termination on malformed input or EOF. The experiment's newline protocol is incompatible with that framing; no host integration is claimed. Before any production package: implement the framed protocol separately, pass both locales and negative tests, then run the actual AppShelf plugin-host lifecycle on an isolated Windows runner. Keep production opt-in and privacy semantics, and do not substitute the laboratory commands for the host protocol.

## Stage 3 — separate host lifecycle spike

The CI-only `host-probe` uses Rust + serde/serde_json, Win32 windows, and AppShelf API v1 binary framing. It uses a **different plugin ID** (`mishakov1c.clipboard.rustlab`) and version 0.0.1 to avoid replacing the production plugin. It does not read the clipboard or create history/settings data. It validates frame size, root duplicate fields, request version, increasing IDs, hello identity/path/locale, and terminates on malformed input or EOF. It supports ping, background lifecycle, open/settings windows, and cooperative shutdown.

CI compiles the actual AppShelf PluginProtocol/PluginPackages/PluginRuntime sources pinned to ea7bd499a08ca3f9cfebed2c66d7d5c27c9c00d5 (same as production plugin CI), uses a disposable package/profile, and checks trust, install disabled, enable, localized windows, restore, close/reopen, health, disable, disposal and uninstall. The lab package is not uploaded or released. This spike does not yet connect the stage 2 clipboard engine or validate the full AppShelf executable/UI. Cargo resolves exact direct dependencies and creates a lockfile in CI; the lockfile is not yet committed, so transitive resolution is not reproducible across runs.
