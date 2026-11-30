# ClipboardPlugin 0.4.0 — Rust

Rust + Iced replaces the C#/WPF implementation as the primary development line. This release remains a pre-release until real workstation acceptance.

- Canonical ID: mishakov1c.clipboard. GitHub update source: mishakov1c/app_shelf_clipboard. Canonical tag v0.4.0.
- Improved handling of clipboard changes and delayed rendering: up to five independently validated attempts; 20 ms waits for busy or changed state, fresh owner/sequence each time. Session diagnostics show retries and recovered changes. No guarantee of capturing overwritten clips.
- Rounded navy UI, no light theme, language follows AppShelf (RU/EN).
- Install via Plugin manager, or check plugin previews in AppShelf for existing canonical plugin installations. Disable the experimental Clipboard Rust Preview before installing; its history is separate. No automatic migration; old data remains untouched. Explicit recording consent each session.
- History is local and unencrypted. Automatic paste remains disabled. No PIN or data backup. Do not copy secrets while recording.

Русский: основная версия переведена на Rust + Iced. Добавлены ограниченные повторные попытки захвата при изменении буфера и счётчики восстановлений. Язык наследуется от AppShelf. Обновления из GitHub подключены для обычного ID. Экспериментальный плагин необходимо отключить; его история остаётся отдельно. Для нового плагина нужно включить запись. Реальная приёмка на ПК ещё необходима.
