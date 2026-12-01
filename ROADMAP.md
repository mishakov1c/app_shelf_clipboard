# ClipboardPlugin — план развития

Актуализировано 30.11.2026. Самостоятельный публичный плагин AppShelf. Целевая первая версия 1.0.0; согласованные этапы, требования к приватности, PIN, хранению и приёмке описаны в [плане ClipboardPlugin в roadmap AppShelf](https://github.com/mishakov1c/app_shelf/blob/main/ROADMAP.md#clipboardplugin--согласованный-план-29112026). Этот файл содержит самостоятельные дополнения к нему. Номер версии и начало реализации каждого следующего пункта согласовать отдельно.

## Единый стандарт отображаемых названий (29.11.2026)

- [ ] «Буфер обмена» / Clipboard. Не показывать технический суффикс `Plugin` пользователю. Имя должно соответствовать языку AppShelf (RU/EN) и быть согласовано во всех пользовательских поверхностях: меню «Плагины», менеджер плагинов, настройки и заголовки окон (допустимы уточняющие подписи, например «— Настройки» / «— Settings»). При отсутствии перевода использовать английское отображаемое имя. Технические ID, имена репозиториев, EXE и `.asplugin`, пути данных, идентификаторы команд/индикаторов, источники обновлений и совместимость не менять. Проверить оба языка и обновление существующего пакета.
- [ ] Согласовать метаданные отображаемого имени с [задачей ядра AppShelf](https://github.com/mishakov1c/app_shelf/blob/main/ROADMAP.md#единый-стандарт-отображаемых-названий-плагинов-29112026). Не изменять технический идентификатор `mishakov1c.clipboard`. Проверить соответствие при установке и обновлении плагина, в том числе когда он выключен.

## 0.3.0 development checkpoint (29.11.2026)

- [x] History manager, search, filters, preview, pin/favorite, dark UI, recording control, retention and 5000-row synthetic stress tests accepted for development progression; PR #2 merged. Manual workstation acceptance not performed.
- [ ] GitHub Releases preview distribution and update through AppShelf; publish only after explicitly requested release commit and passing CI. Verify actual 0.3.0 → 0.4.0 update with preserved history before accepting 0.4.0. No stable release yet.

## 0.4.0 Rust development stage

- [ ] Compact quick-access window, configurable global Ctrl+Shift+V, conflict reporting, explicit selected-record paste with foreground validation and manual fallback on Windows restrictions. Suppress own writes; test supported formats and privacy. No PIN/encryption until the corresponding planned stages.

- [ ] Canonical Rust replacement: use the same plugin ID and numeric GitHub release tags. No migration from C# (no users) or experimental Rust; do not delete legacy data. Validate release selection and isolated install, then manual workstation acceptance. Fix capture retries for changed sequence and delayed rendering; retain privacy checks and English/Russian inherited from AppShelf. Automatic paste remains disabled until separate acceptance.

## 0.4.1 — accepted follow-up
- [ ] Start recording when enabled, persist deliberate pause, no retroactive capture. Keep password manager/custom exclusions and privacy markers; allow external clipboard capture while own UI is active. Diagnose rejected EXE basenames and marker names in memory only.
- [ ] Window icon, default Ctrl+Shift+V if available, optional bottom-panel indicator via existing widget API. No AppShelf core changes; navigation redesign is separate.
