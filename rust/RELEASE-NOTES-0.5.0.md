# ClipboardPlugin 0.5.0

- Native-resolution preview, lightweight thumbnails, draggable persistent divider, compact actions and contextual row actions. Format selector hidden for single-format entries. Local timestamps, source, size and image dimensions.
- Separate image viewer: double-click/Open image, Fit, 100%, wheel zoom, pan, explicit PNG export and Esc. Viewer lifetime tied to manager.
- Quick access remembers the original foreground window and focused field. Enter/double click requests rich paste, Shift+Enter plain text, Ctrl+C copies only, arrows navigate, Esc closes. Revalidate window, process lifetime, clipboard sequence and focus before sending Ctrl+V. No elevation/UIPI bypass. Copy-only fallback; no assertion that the target accepted the data. Focus and input cannot be atomic on Windows.
- Recording state and Settings in the manager. Preserves 0.4.1 history, settings, privacy exclusions, pause and update source. No database migration.
- RU/EN inherited from AppShelf; preliminary release pending real workstation acceptance.

Русский: увеличенный предпросмотр оригинала, изменяемая ширина панели, компактные действия и контекстные команды, отдельный просмотрщик с масштабированием, быстрый доступ с вставкой в исходное поле и безопасным резервным копированием в буфер, состояние записи и настройки в менеджере. Ручная приёмка обязательна.
