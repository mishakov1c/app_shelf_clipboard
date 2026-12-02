# ClipboardPlugin 0.5.6

## Русский
- Исправление предпросмотра многострочного текста: табуляции отображаются четырёхпозиционными отступами, CRLF и CR преобразуются в LF только для отображения; включена полноценная обработка Unicode-шрифтов.
- Сохраняются ширина панели, перенос длинных строк и выбор обычного/моноширинного шрифта.
- Исходные данные истории, копирование и вставка, RDP и изображения не менялись.
- Добавлены регрессии на код 1С с табуляциями, смешанные окончания строк, длинный текст и сохранность байтов. Визуальная проверка пользователем 02.12.2026 пройдена. Длительные замеры ресурсов отложены. Установить поверх 0.5.5 и явно включить плагин.

## English
- Display-only tab expansion to four-character stops and CRLF/CR normalization; advanced Unicode shaping for multiline text preview.
- Full-width wrapping and persisted proportional/monospace font selection retained. Original history bytes, copy/paste, RDP and images unchanged.
- Regression tests for Cyrillic code, tabs, mixed line endings, long lines and exact stored bytes. Desktop rendering accepted by the user on 2026-12-02. Extended resource measurements deferred. Install over 0.5.5 and enable explicitly.
