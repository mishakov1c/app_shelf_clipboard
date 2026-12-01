# ClipboardPlugin 0.5.3 — Pre-release

## Русский
- Исправлены очередь и обработчик открытия настроек; новые/существующие окна активируются, свёрнутые восстанавливаются. Возврат фокуса не отменяет ручное переключение пользователя; постоянного TopMost нет.
- Все сохранённые форматы показаны компактно, предпросмотр локализован; тёмная тема всех dropdown и единый порядок TXT, HTML, RTF, остальные.
- Ограниченные повторные попытки чтения буфера и категориальная диагностика без содержимого. Явные запреты истории/облака по-прежнему соблюдаются; политика RDP не ослаблена.
- Восстановление PNG дополнено временным DIBV5 без увеличения базы. Исходный PNG сохранён; тесты проверяют размеры, RGBA и прозрачность.
- Числовая версия манифеста остаётся 0.5.3, предварительность задаёт GitHub Pre-release. Следующий предварительный выпуск увеличивает числовую версию. Технический ID и данные сохранены.
- GUI/RDP и вставка изображений в реальные приложения пока не подтверждены. Локальный native clipboard probe заблокирован Access denied; полная регрессия выполняется в CI. Это не стабильный релиз.

## English
- Fixed queued settings requests/replies; explicit new/existing window activation, minimized restore and guarded return focus without permanent TopMost.
- Compact multi-format labels, localized preview names, consistent dark dropdowns and TXT/HTML/RTF ordering.
- Bounded clipboard retries and categorical payload-free diagnostics; privacy refusals remain enforced.
- Original PNG plus a transient DIBV5 compatibility representation, without storing redundant image data.
- Manifest version remains numeric 0.5.3; GitHub's Pre-release flag identifies the preview. Later previews increment the numeric version. Technical ID and user data remain unchanged.
- Real desktop/RDP/application paste acceptance remains unverified; full regression runs in CI. Local private-window-station probe was blocked by Access denied.
