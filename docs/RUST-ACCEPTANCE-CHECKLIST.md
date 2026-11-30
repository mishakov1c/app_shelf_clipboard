# Future Rust plugin: acceptance parity

This is a test contract, not authorization to replace the production plugin. The reference
is C#/WPF 0.4.0 at `f2b46c53541c09ddc28d7a4bf33ad1c5b2729969` plus the
uncommitted extended tests in this branch. Test equivalent observable behavior; do not
port C# private-field reflection into the Rust implementation.

## Safe tests (no system clipboard)

- Insert 5001 distinct snapshots through the real storage API, not direct SQL seeding.
  Retain 5000, evict the oldest, verify survivor identities and exact payload bytes.
- Enforce 20-MiB serialized item, 240-MiB logical payload and 248-MiB SQLite limits.
  Observe database + transaction files against the 512-MiB budget; distinguish sampled
  evidence from an absolute bound. Use an isolated quota volume for real disk exhaustion.
- Evict unpinned before pinned; reject count/payload overflow when everything is pinned
  without modifying existing content.
- Retain an unpinned item exactly at 30 days, expire it one millisecond later.
  Never expire pinned items.
- Hold a separate SQLite write transaction: bounded BUSY/LOCKED failure.
- Inject FULL and write ABORT; check rollback, payload/hash/source/flags, integrity_check,
  continued writes and reopen. Include failures after pruning/eviction has started.
- Migrate a real schema-v1 fixture transactionally to v2. Preserve payload/digest/pinned;
  backfill metadata. Exercise existing v2 independently. Reject unsupported schemas.
- On startup and restart, recording remains off. Initialization may migrate and prune
  existing history; verify logical survivors rather than database-file hashes.
- Run actual AppShelf API-v1 installer/runtime in RU/EN: trust refusal, disabled install,
  enable, windows, restore, close/reopen, ping, disable, reenable, disposal and uninstall.
- Without backup consent, CaptureBackup contains inventory only, no plugin data files.
  Separately verify the full AppShelf ZIP path, not just this document.
- Seed synthetic history with recognizable values. Check allowed top-level IPC fields
  and nested command fields, no history content in hello/ping/background/shutdown or errors,
  empty stderr in tested paths, and no unexpected data/log files.
- Malformed/oversized/truncated frames, duplicate JSON fields, invalid IDs/API, pre-hello
  request and EOF terminate safely without payload logging.
- Permit only validated window-placement metadata and explicitly seeded disabled-hotkey
  settings outside SQLite; do not mistake these files for recording.
- Measure recording-off CPU (one-core and machine normalization), sampled peak private
  bytes/working set, ping count/max roundtrip, closed windows and open settings.
  Use the same machine, workload, warmup and sampling interval for comparisons.
  A short diagnostic is neither a performance threshold nor a long-run leak test.

## Isolated Windows desktop only

Never exercise these in the user's shared clipboard session. Use an ephemeral hosted
Windows runner or disposable VM and synthetic values, not a backup of the real clipboard.

- Actual Unicode/HTML/RTF/PNG/DIB/DIBV5/HDROP and mixed formats; inspect exact SQLite payloads.
  Certify raw DIB independently when Windows supplies synthesized DIBV5.
- Explicit recording consent, no retroactive capture, recopy dedup, burst consistency,
  busy clipboard retry, delayed rendering and recovery.
- Owner/foreground application exclusions and every supported privacy marker, including
  malformed values and unknown owner.
- Active recording across settings close; stop/reenable, disable, host shutdown/crash,
  restart off; disk/storage failures must not block UI/IPC and must stop/report capture.
- Manager search/filter/pin/favorite/delete/clear and image preview at 5000 entries.
  Exercise quick-window/hotkey and any future paste separately with target validation.
- Matched active and inactive resource states, long-duration recording, repeated window
  cycles and selection churn. Experimental Rust/AOT probes are not equal-feature evidence.

The safe checks do not certify native capture, active error propagation, full-host ZIP
backup, visual UX, forced crashes, physical disk exhaustion or long-term stability.
