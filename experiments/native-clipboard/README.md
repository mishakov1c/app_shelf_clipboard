# Native clipboard experiment — 29 November 2026

Research branch only. No `.asplugin`, release, production code migration or change to the current AppShelf API. Both native probes refuse to start outside ephemeral GitHub-hosted Windows. They recognize only synthetic ASCII clipboard fixtures from the benchmark writer PID and store them in disposable databases.

## What is compared

- Rust (1.85.1, optimized x64 MSVC, direct Win32 FFI) and C# (.NET 8 Native AOT, x64, P/Invoke) use identical Win32 window/listener behavior, the OS winsqlite3 library, the same text-only schema and the same fixture set. Both use an independent native window with an ordinary read-only edit control, not WPF. Each has a small laboratory-only stdin command protocol, not production AppShelf IPC.
- The actual ClipboardPlugin 0.3.0 WPF implementation is measured on the same runner using its existing hosted desktop harness. It includes the production runtime/IPC, privacy policy, richer storage and UI, thumbnails and other functionality. The WPF workload is a reference, NOT an equal-feature benchmark. Search times in particular are not directly comparable (SQL instr vs full payload search and UI Automation). Native probes do not implement HTML/RTF, file paths, images, real search UI, hotkeys, PIN, full retention, backup or paste.

The matched native test checks explicit opt-in, actual Win32 clipboard notifications for 12 writes, stop, 5000 synthetic rows, search hit/miss/all, window open/close and clean shutdown. For each state settle four seconds, then sample 12 seconds; report working set, private bytes and CPU percent of one logical core. Startup measures process start to ready, not installed host start. No memory trimming or forced GC. EXE size is not the full package footprint. Native results are initial feasibility evidence only; do not decide on a rewrite before equivalent functionality and long-running measurements.

Targets (hypotheses, not guarantees): ~20 MiB background, ~50 MiB window; near-zero idle CPU. Compare private bytes separately from working set. Keep the 0.4.0 development branch independent.

Run only through experimental workflow; no production releases are triggered.
