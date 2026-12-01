# ClipboardPlugin 0.4.1

- Capture starts on enabling the plugin; Pause / Resume stays available and intentional pause survives restart. Existing history preserved, no retroactive capture. Unencrypted local history: avoid copying secrets.
- Capture allowed while own UI is foreground; password-manager exclusions, custom exclusions and restore/privacy markers remain enforced. Session diagnostics show bounded rejected EXE basenames and exact fixed privacy marker names; never store or log these diagnostics.
- Optional Clipboard bottom-panel indicator opens history on click, using AppShelf API v1. Default Ctrl+Shift+V when free, with existing shortcut settings; quick search focused. Native window icon.
- Russian/English follows AppShelf. Automatic external paste still disabled. No core modifications.

Русский: запись начинается при включении плагина, ручная пауза сохраняется. Скриншоты при активном окне плагина разрешены, исключения и маркеры приватности сохранены. Диагностика показывает имя исключённого EXE или маркер только в памяти. Индикатор нижней панели открывает историю, Ctrl+Shift+V — быстрый доступ. Добавлена иконка окна. Требуется проверка на рабочем ПК.
