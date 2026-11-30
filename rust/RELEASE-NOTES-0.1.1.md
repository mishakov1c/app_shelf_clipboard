# Clipboard Rust Preview 0.1.1 — experimental

## Что нового
- В настройках появился раздел «Диагностика записи»: число сохранённых клипов, дубликаты, исключения владельца и активного приложения, маркеры приватности, изменение содержимого буфера, неподдерживаемые форматы, недоступные данные, превышение размера, занятость буфера и ошибки хранения.
- Счётчики текущего сеанса, последние 12 результатов. Обновление и сброс вручную. Диагностика не записывает содержимое, пути или имена приложений на диск.
- Скруглённые кнопки, поля, списки и панели; тёмно-синяя палитра вместо серой. Светлая тема удалена.
- Правила захвата пока не изменены: версия предназначена для поиска причины пропуска клипов, а не заявленного исправления пропуска.

## Обновление
Установите `ClipboardRustPreview-0.1.1.asplugin` поверх версии 0.1.0 через менеджер плагинов AppShelf. Не удаляйте старый плагин или его данные. ID остаётся `mishakov1c.clipboard.rustpreview`, путь истории и схема не меняются. После обновления включите плагин и явно разрешите запись заново. Обновление через GitHub пока не подключено: C# и Rust используют один репозиторий и разные ID. Для безопасного онлайн-обновления нужен отдельный канал релизов. C#-версия не затрагивается.

## Проверка пропусков
Откройте настройки, сбросьте счётчики, повторите копирование текста и скриншотов, затем нажмите «Обновить диагностику». Сравните причины пропуска; не отправляйте содержимое личных клипов. Счётчики отражают полученные уведомления Windows, а не гарантированное число всех операций копирования.

## English
Diagnostic preview with session-only capture outcome counters and the last 12 outcomes, manual refresh/reset, rounded navy dark-only UI and no theme switch. Capture policies and schema unchanged. Install manually over 0.1.0 using AppShelf's plugin manager; enable and grant fresh session recording consent. Existing Rust preview data is retained by the same plugin ID and path; no C# migration. The mixed-repository update feed is deliberately disabled. This is a diagnostic release, not a verified fix for missing screenshots. Actual PC acceptance remains pending.

History remains local and **unencrypted**. Never record passwords, tokens or other secrets. No PIN, automatic external paste or plugin-data backup. Verify the SHA-256 file. Source and GPL-3.0 license are available at the release tag.
