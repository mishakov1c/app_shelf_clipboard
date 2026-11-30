# Clipboard Rust Preview 0.1.0 — experimental

Separate Rust + Iced implementation of the AppShelf clipboard history plugin. This is an early experimental prerelease for manual Windows testing, not a stable replacement for the C# plugin.

## Features
- Explicit opt-in recording for the current session, pause/resume, local history.
- Unicode text, HTML, RTF, supported PNG/DIB images and file paths; deduplication, search, filters, favorites, pins, preview and deletion.
- Compact quick access, configurable Ctrl+Shift shortcut, explicit formatted or plain-text copy.
- Built-in password-manager exclusions, editable EXE exclusions, Windows privacy marker handling.
- Separate host and UI processes; UI closes independently.

## Install
Download `ClipboardRustPreview-0.1.0.asplugin`, install it through the AppShelf plugin manager, enable the plugin and open its settings to explicitly allow recording. Tested against AppShelf 2.26.0 runtime. Windows x64 experimental build. The existing C# plugin is separate; disable it during testing to avoid simultaneous recording and shortcut conflicts.

## Privacy and limitations
- Recording starts disabled every session. History is **local and unencrypted**; do not record passwords, tokens or other confidential information. Exclusions cannot guarantee detection of all secrets.
- Separate ID `mishakov1c.clipboard.rustpreview`; fresh history/settings, no C# migration or deletion. No plugin-data backup manifest.
- Automatic paste into external applications is disabled in this preview. Copy explicitly, then paste manually.
- No PIN or encryption. Some image layouts and clipboard events may be skipped; physical-workstation acceptance and candidate-specific long-duration resource measurements remain pending.
- CI uses disposable synthetic clipboard data. The lab resource workload targets <=20 MiB background and <=50 MiB with the manager open; measurements are not a guarantee for this release on every machine.
- Verify SHA-256 using `SHA256SUMS.txt`. Source and build instructions are available at the release tag (GPL-3.0 license in the repository).

## Русский
Экспериментальная версия для проверки на реальном ПК. Установите пакет через менеджер плагинов AppShelf, включите его и разрешите запись в настройках. История хранится отдельно от C#-версии, без шифрования. Не записывайте конфиденциальные данные. Автоматическая вставка отключена: копируйте запись и вставляйте вручную. Миграции, PIN и автоматического бэкапа истории нет. Стабильный релиз не заявляется.
