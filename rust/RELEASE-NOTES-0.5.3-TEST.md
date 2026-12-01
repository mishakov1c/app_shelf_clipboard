# ClipboardPlugin 0.5.3 — local diagnostic test build

Not a public release. Same plugin ID, storage and privacy policy as 0.5.2.

Historical local build identifier: 0.5.3-test.3. Current prerelease notes are in RELEASE-NOTES-0.5.3.md; builds now run in CI, with numeric version 0.5.3 and GitHub Pre-release.

Follow-up user acceptance:
- Settings requests now grant foreground permission to the host, and both new and reused windows are explicitly activated and checked. Minimized windows are restored. Settings/image viewer are owned by their caller without TopMost; closing returns to the saved caller only while our window still has foreground focus.
- History/quick windows share the activation/return path. Repeated opening of the same image viewer reuses it; selecting another image/format replaces the previous viewer.
- All four pick lists explicitly style their dark overlays as well as their fields. Preview and row formats share TXT, HTML, RTF, then remaining formats in RU/EN. Accepted row decoration is unchanged.
- PNG restoration adds a transient full-resolution DIBV5 with straight alpha. Windows can synthesize CF_DIB/CF_BITMAP, which PNG-only clipboard data cannot provide. Original PNG bytes/metadata are retained; no derived representation is added to the database. Legacy consumers that discard alpha cannot be made transparency-aware by clipboard formats alone.
- Legacy .NET bin/obj output is narrowly ignored, not deleted; Rust sources remain tracked. Package audit checks exact inventory, native PE/absent CLR header and DLL imports. MSVC native runtime dependency is not a .NET dependency.

- Session diagnostics show categorical states for CanIncludeInClipboardHistory and CanUploadToCloudClipboard: absent, explicit deny (0), allow (1), invalid value, invalid size, read error, or not checked.
- No clipboard payload, arbitrary flag value or raw bytes are included in diagnostics.
- Checks remain fail closed and short circuit: a denied history marker leaves the cloud marker unexamined.
- History settings commands now survive background status requests; duplicate clicks are coalesced. The other top-panel actions remain local and independent.
- Follow-up: fixed actual reply handling for status/settings acknowledgements, not just queue logic. Added receiver-level regressions and repeated click/acknowledgement cycles after failed user acceptance of the previous package.
- History rows show compact badges for every stored format. Preview names are user-friendly and localized; HTML/RTF filters match multi-format clips. Internal IDs, payloads and the existing database schema are unchanged.
- Read-only BLOB header inspection obtains exact PNG/DIB/DIBV5 distinctions only for visible rows; image payloads are not loaded merely to display badges.
- Settings no longer open/read the history list or payloads.
- Capture retries busy/changed/unavailable snapshots at most five times, with four 50-ms waits. Only on the final fresh snapshot may temporarily unavailable formats be omitted; malformed/oversized data and privacy denials remain terminal.
- Diagnostics retain marker categories and identify omitted formats using a fixed mask, never payloads.
- Install over the existing plugin using AppShelf's package installer; do not uninstall or delete plugin data. Recording behavior and stored settings remain unchanged.
- Real RDP validation is pending the user's synthetic test and photographs of diagnostics. Do not send the history database or real clips.

Real RDP and physical mouse/foreground acceptance remain pending. A present denying/unreadable privacy flag is still rejected deliberately.

If 0.5.3 is already installed, use the accompanying AppShelf manual-update test build: it permits explicitly confirmed same-version reinstallation, with process stop, package backup and preservation of plugin data. Older AppShelf versions may reject the same package version.
