# ClipboardPlugin 0.5.4 — Pre-release

## Русский
- Текстовый предпросмотр занимает доступную ширину правой панели; вертикальная прокрутка справа, длинные строки переносятся по словам или символам. В дополнительных действиях можно выбрать моноширинный либо обычный шрифт. Выбор сохраняется; данные и копирование не меняются.
- Узкое исключение для системного RDP: только подтверждённые rdpclip.exe/mstsc.exe из системного каталога Windows в текущем сеансе могут пропустить DWORD CanIncludeInClipboardHistory=0. Остальные запреты, включая CanUploadToCloudClipboard=0, исключения EXE и повреждённые маркеры, сохраняются. RDP не сообщает, выставлен ли этот флаг исходным удалённым приложением или транспортом: не копируйте конфиденциальные данные при записи.
- Неизвестный владелец повторно проверяется в пределах прежних пяти попыток, но не разрешается без идентификации. Диагностика различает отсутствие окна, недоступный PID и недоступный процесс; исключение RDP отмечается категориально. Без payload, PID, путей или журналов на диске.
- Схема SQLite, ID, история, настройки, PNG и API v1 неизменны. Обновляйте поверх существующего пакета; включите его явно после установки.
- Предварительный выпуск для ручной проверки RDP, компоновки, вставки и длительных ресурсов. Стабильный статус только после приёмки.

## English
- Full-width wrapping text preview, right-edge vertical scrolling and a persisted proportional/monospace font action. Stored bytes and image preview are unchanged.
- A narrowly scoped history-deny DWORD exception for verified system-directory rdpclip.exe/mstsc.exe in the current session only. Cloud deny, other privacy markers, invalid flags and executable exclusions remain enforced. RDP cannot reveal whether a remote application or the transport set the history flag; avoid recording secrets.
- Unknown owners get bounded retries and categorical diagnostics, never unconditional capture. No payloads, process IDs, paths or disk diagnostic logs.
- Same SQLite schema, plugin ID, history, settings, PNG and API v1. Install over the existing package and explicitly enable it.
- Pre-release pending real RDP, desktop and long-running resource acceptance.
