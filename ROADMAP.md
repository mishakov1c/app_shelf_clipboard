# ClipboardPlugin — план развития

## Ревизия 20.12.2026

- **CB-001 — закрыто:** ускорение открытия буфера принято по итогам ревизии. Предыдущие замеры и варианты реализации ниже — история; не считать их активным дефектом. CB-007 — отдельные отложенные длительные замеры.
- Текущая стабильная версия — [1.0.0](https://github.com/mishakov1c/app_shelf_clipboard/releases/tag/v1.0.0).
- **AS-001 / AS-002 · 8/10** — общий UI/UX-аудит сохраняется; объём по конкретному экрану согласовывается отдельно.

## Процесс с 01.12.2026
- CI-first: локально только целевые проверки; полная регрессия, сборка и предварительная публикация — GitHub Actions после `release-beta: ClipboardPlugin 0.5.5` и push пользователя.
- Версия 0.5.5 принята для первого стабильного выпуска; суффиксы -beta.N для плагинов не вводятся. Следующий предварительный выпуск увеличивает числовую версию.
- Push/merge в main и стабильные релизы только после отдельного разрешения пользователя. Ранее выполненные локальные проверки не повторяются. Локальный private-station probe был BLOCKED (Access denied), отдельный probe в hosted Windows CI прошёл.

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

## 0.5.0 — approved 01.12.2026
- [x] 0.4.1 manual workstation acceptance: user confirmed all checks including screenshots, automatic recording, update, shortcut, indicator and window icon.
- [ ] Native-resolution selected image preview; lightweight thumbnails, resizable persistent divider, compact action toolbar, contextual row actions and timestamp/source/size. No schema migration.
- [ ] Separate image viewer: fit/100%, wheel zoom, pan, explicit export, Esc and double click.
- [ ] Quick access: safe original-target paste, Enter, Shift+Enter plain, Ctrl+C copy, double click, arrows even while search is focused, close after paste, fallback copy if target inaccessible; no unsafe input on focus change. Retain existing lab-only regression, add isolated real-package tests.
- [ ] Show live recording status and settings access in manager, verify both locales and 0.4.1 upgrade. Publish only after all agreed functionality and CI acceptance.

Implementation branch: manager native-resolution preview, compact actions and contextual row menu, persisted divider, image viewer, original-target quick paste and keyboard navigation, manager recording state/settings access. All remain pending integrated Windows CI and manual acceptance. The context actions appear beneath the selected row, not in a floating native popup. No main/release changes until acceptance.

## 0.5.1 — approved 01.12.2026
- [ ] Replace font glyph buttons and flags with cached geometry-based icons and localized tooltips; blue pinned, gold favorite. Keep rare actions behind compact icon menus.
- [ ] Independent configurable history shortcut (default Ctrl+Shift+H when free); keep existing quick shortcut and reject conflicts without replacing either key. Persist both and reuse manager window.
- [ ] Quick access: image thumbnails and selected full-resolution image preview; hide preview when text is selected. No changes to storage, capture, or paste safety.
- [ ] Windows CI, screenshots and real workstation acceptance before stable release.

## Будущие доработки — компактный индикатор (01.12.2026)

- [ ] Согласовать с общей задачей [ядра AppShelf](https://github.com/mishakov1c/app_shelf/blob/main/ROADMAP.md): не повторять Clipboard / «Буфер обмена» в содержимом одноимённого индикатора; выводить только состояние записи, паузы или ошибки. Клик по-прежнему открывает историю; содержимое клипов не показывать. Сохранить ID и совместимость API, проверить RU/EN. Согласовано к реализации 01.12.2026 в 0.5.2 Preview. Добавлены проверки всех состояний RU/EN и точного текста в собранном пакете. CI и ручная приёмка ожидаются.

## 0.5.6 — исправление предпросмотра текста (02.12.2026)

- [x] Пользователь обнаружил квадраты вместо отступов и растянутые символы в предпросмотре кода 1С в 0.5.5 Stable. Исправление: табуляция на четырёхпозиционные остановки и CRLF/CR → LF только при формировании отображаемого текста, advanced shaping для Unicode, ширина и перенос WordOrGlyph сохранены.
- [x] Добавлены регрессии табуляции, кириллицы, CRLF, пустых строк, длинных строк, HTML/RTF и обоих режимов шрифта; проверяется исходный текст и точные байты записи SQLite.
- [x] CI и публикация Pre-release: PASS ([CI](https://github.com/mishakov1c/app_shelf_clipboard/actions/runs/46794065983)). Ручная визуальная приёмка пользователем 02.12.2026: «все там нормально». Стабильная публикация разрешена; используется тот же пакет, без пересборки и смены тега. Точный источник прежних артефактов не доказан; RDP, хранение, восстановление клипов и ускорение запуска истории не менялись. Длительные замеры ресурсов остаются отложенными.

## Будущая доработка — скорость открытия истории (02.12.2026)

- [ ] Пользователь отметил ощутимую задержку при открытии истории кликом по индикатору буфера обмена. Измерить время до появления окна и готовности к взаимодействию при первом и повторном открытии, с пустой и большой историей. Разделить затраты на IPC, запуск/активацию UI-процесса, инициализацию Iced, чтение SQLite, выборку записей и загрузку миниатюр. Изучить ленивую загрузку и показ отзывчивого окна до полной подготовки данных; не держать UI-процесс постоянно в памяти без подтверждённой пользы. Сохранить приватность, формат истории и работу фокуса, не ухудшать фоновые CPU/RAM. Сравнить замеры до/после; способ реализации и приоритет согласовать отдельно. В 0.5.5 не включать.

## 0.5.5 — исправление RDP (02.12.2026)

- [x] Для подтверждённого системного RDP разрешены оба явных DWORD-запрета (history и cloud); история остаётся локальной. Другие маркеры, исключения приложений и ошибочные значения не обходятся. Нет настройки и нет разрешения для неизвестного владельца.
- [x] Регрессия двух нулей, матрица состояний маркеров и обновление пакета 0.5.4 → 0.5.5 в CI. Принятый интерфейс 0.5.4 не меняется.
- [x] CI и публикация [0.5.5](https://github.com/mishakov1c/app_shelf_clipboard/releases/tag/v0.5.5): PASS, 64 уникальных теста, 0 ошибок; [CI](https://github.com/mishakov1c/app_shelf_clipboard/actions/runs/46705355685). Ручная приёмка RDP 02.12.2026: PASS («заработал»). Длительные замеры CPU/RAM отложены по решению пользователя.
- [x] 0.5.5 принят для первого Stable; повышение статуса существующего пакета без пересборки/ретега. SHA256 `9f267865c2a7ae71d3481faa6d8bcd7241b04da21ac2c5903a51c0c951b32f50`. Фактический статус публикации — по ссылке релиза. PIN/шифрование и прочий будущий функционал не входят в этот этап.

## 0.5.4 — кандидат первого стабильного выпуска (01.12.2026)

- [x] Текстовый предпросмотр: ширина панели, вертикальная прокрутка справа, перенос длинных строк и сохраняемый моноширинный шрифт.
- [x] Узкое исключение для history-deny DWORD подтверждённых системных процессов RDP; остальные privacy gates остаются. Происхождение флага на удалённой стороне неразличимо.
- [x] Ограниченные повторы неизвестного владельца, категориальная диагностика без содержимого; неизвестный владелец по-прежнему блокируется.
- [x] CI и публикация 0.5.4: PASS. Ручная приёмка 02.12.2026: ширина, перенос строк, моноширинный шрифт PASS; RDP FAIL (оба DWORD равны 0; первый пропущен, второй блокирует). Длительный CPU/RAM пользователь отложил.
- [x] Пользователь ранее подтвердил обновление 0.5.3, открытие настроек поверх истории, захват скриншотов и вставку изображения в OpenCode; RDP оставался открытым.

## 0.5.3 — диагностика RDP и проверка панели (01.12.2026)

- [ ] Тестовая локальная сборка: различать отсутствие, запрет (0), разрешение (1), некорректное значение, неверный размер и ошибку чтения CanIncludeInClipboardHistory / CanUploadToCloudClipboard. Только категории в памяти, без содержимого. Сохранить прежние отказы и порядок проверок: второй маркер после отказа первого не читать, показывать «не проверялся». Публичный релиз не разрешён.
- [x] После согласования исправлена шестерёнка: ограниченная очередь пользовательской команды 0x106, приоритет перед фоновым 0x107, объединение повторных кликов, быстрый опрос ответа только пока запрос выполняется. Добавлены регрессии очереди и обработки верхней панели.
- [x] Верхняя панель: Refresh, TogglePreview и History actions независимы от manager IPC; модельные регрессии успешны. Мышиные/foreground проверки на изолированном Windows-стенде ещё нужны.
- [x] Настройки отделены от открытия/обновления списка истории; убран требовавший чтения summary счётчик. Добавлена регрессия отсутствия watch/rows/detail после Refresh/Tick.
- [x] Busy/Changed/Unavailable: максимум пять свежих снимков и четыре паузы по 50 мс. На последней попытке недоступное содержимое формата можно пропустить, сохранив другие части только из того же снимка. Ошибки конфиденциальности, повреждения и размера не обходятся. Пропуски отражаются только фиксированной маской форматов, без содержимого.
- [x] Синтетические регрессии чтения проверяют частичный снимок, отказ при смене owner/sequence, неизменность маркеров, отказ для повреждения/размера/пустого снимка и отсутствие смешивания попыток. Системный буфер в этих тестах не используется.
- [ ] Окончательная приёмка RDP и GUI у пользователя; правила приватности не менять до отдельного решения, публичный релиз не создавать.
- [x] По пользовательскому фото подтверждён явный CanIncludeInClipboardHistory=0; cloud flag не проверялся из-за short circuit. Это намеренный отказ действующей политики, не ошибка GetClipboardData. Политику не менять.
- [x] Повторное исправление шестерёнки после 2 срабатываний из 6–8: complete(tag) вынесен из ветки tag<=5 в apply_host_reply; receiver/handler и 20 последовательных циклов проверены. Требуется повторная ручная приёмка.
- [x] Компактные TXT/HTML/RTF/PNG/DIB/DIBV5/ФАЙЛЫ в строке каждого клипа, понятные названия предпросмотра RU/EN и регрессии всех фильтров. Форматы читаются только для видимой страницы через read-only SQLite BLOB headers; без чтения payload для значков, изменения схемы или переписывания истории. Высота строк не увеличивается. Локальная сборка помечена 0.5.3-test.2.
- [x] 0.5.3-test.3: реализованы явная активация новых/существующих окон, восстановление свёрнутых, возврат в исходное окно при закрытии без TopMost и без перехвата фокуса у другого приложения. Модельные регрессии PASS; ручная приёмка settings/history/quick/viewer ещё требуется.
- [x] 0.5.3-test.3: единая тёмная тема поля и overlay всех четырёх dropdown, порядок TXT/HTML/RTF/остальные RU/EN. Принятое оформление строк сохранено; автоматические проверки PASS, визуальная приёмка pending.
- [x] 0.5.3-test.3: восстановление исходного PNG плюс временный DIBV5 с alpha; Windows поддерживает синтез CF_DIB. БД не растёт, PNG не меняется; pixel/alpha/dimensions regression PASS. Изолированный native clipboard probe BLOCKED (CreateWindowStation Access denied), реальная вставка требует ручной проверки. Итог 44 library + 3 host + 10 UI PASS, один ignored/BLOCKED probe; build/package/installer PASS.
- [x] Аудит старых .NET-артефактов: существовали до перехода на Rust в 159b3e8; прежний .gitignore потерял bin/obj при переходе. Добавлены узкие /src/** и /tests/** ignore, Rust-исходники не исключены. Пакет/PE проверяются NativePackageAudit.ps1. Не коммитить изменения до отдельного решения, публичный релиз запрещён.

## Бэклог — полноценный виджет буфера обмена (03.12.2026)

- [ ] Виджет в основном рабочем пространстве AppShelf, отдельно от существующего индикатора нижней панели: состояние записи/паузы, опциональное число записей, открытие истории, явные команды управления в рамках текущих возможностей. Как вариант — последние записи и быстрый доступ к закреплённым, только при явном разрешении пользователя на показ содержимого. По умолчанию содержимое скрыто; исключения, пауза, будущая блокировка и приватность действуют также на виджет/IPC. Не выводить секреты и историю в логи/бэкапы, не расширять доступ к буферу, не дублировать мониторинг; ограниченные снимки и обновление. Согласовать размещение, размер, RU/EN, темы и API с [ядром](https://github.com/mishakov1c/app_shelf/blob/main/ROADMAP.md). Это уточнение уже существующей идеи из плана ядра, а не изменение текущего релиза. Версию, приоритет и начало разработки согласовать отдельно.


## Текущий приоритет (04.12.2026)

Пользователь заинтересован сейчас только в ускорении открытия истории. Остальные задачи, включая PIN, Hello, шифрование, виджеты и новые функции, отложены. Сначала объяснить подход; реализация отдельно после согласования. Исходники main: host.rs запускает отдельный clipboard_integrated_ui.exe либо активирует существующий; ui.rs App::with_mode синхронно вызывает check_revision/reload, reload получает список, load_page читает форматы/изображения и select/choose готовит предпросмотр. Это подтверждённые участки работы до показа, но доли времени ещё не измерены. Предложение: измерить cold/warm launch, время первого кадра/интерактивности и готовности первой страницы, затем вынести загрузку списка и предпросмотра из инициализации UI, использовать порционное чтение/ограниченный кеш миниатюр и отмену устаревших запросов. Не менять базу, приватность и безопасность вставки без необходимости; постоянный UI-процесс только если замеры обоснуют, отдельно согласовать. Данные для тестов синтетические; измерения на 0/500/5000 записей с текстом/изображениями, не логировать содержимое. Номер релиза и реализацию не назначали.
