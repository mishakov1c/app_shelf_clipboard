# ClipboardPlugin 0.5.5

## Русский

- Исправлена причина отказа RDP, выявленная пользователем в 0.5.4: одновременно CanIncludeInClipboardHistory=0 и CanUploadToCloudClipboard=0. Для уже подтверждённых системных rdpclip.exe/mstsc.exe в текущем сеансе оба явных DWORD-запрета допускают локальную историю. Облачной передачи нет.
- Остальные маркеры приватности, исключения приложений, неизвестный владелец, повреждённые и недоступные значения по-прежнему блокируют запись. Происхождение флагов на удалённой стороне неразличимо; не записывайте конфиденциальные данные.
- Принятые пользователем ширина предпросмотра, перенос строк и выбор шрифта не менялись. Формат данных и ID прежние. Установить поверх 0.5.4, затем включить плагин.
- Регрессия двух нулей и матрица маркеров добавлены. Реальная проверка RDP пользователем 02.12.2026 прошла. Длительные замеры ресурсов отложены пользователем.

## English

- Fix the RDP case reported in 0.5.4: both history and cloud DWORD flags were explicit zero. For verified Windows system-directory rdpclip.exe/mstsc.exe in the current session only, both explicit DWORD denials now permit local history. No cloud upload.
- Other privacy markers, executable exclusions, unknown owners, malformed or unreadable flags remain blocking. The remote origin of the flags is indistinguishable; do not record secrets.
- Accepted preview width, wrapping and font selection are unchanged. Same plugin ID and data format; install over 0.5.4 and enable explicitly.
- Added regression for the reported pair of zeros and marker-state matrix. Real RDP acceptance passed on 02.12.2026; long-running measurements deferred by the user.
