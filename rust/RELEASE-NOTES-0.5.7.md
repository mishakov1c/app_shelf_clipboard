# ClipboardPlugin 0.5.7

## Русский

- История с изображениями открывается быстрее. Сначала загружаются миниатюры видимых записей и небольшой запас для прокрутки. Остальные подгружаются по мере просмотра.
- Выбранное изображение остаётся в исходном разрешении. Формат базы, содержимое истории, настройки и быстрый доступ не менялись. После закрытия окна процесс интерфейса завершается.
- В тесте на Windows с 5000 записями и 20 изображениями на первой странице время от команды открытия до отклика окна сократилось с 337 до 208 мс. Это медиана пяти повторных открытий на синтетических данных. На вашем ПК результат может отличаться.
- Установите поверх 0.5.6 и снова включите плагин в AppShelf. Проверьте открытие истории, прокрутку списка и предпросмотр изображений.

## English

- History with images opens faster. Only thumbnails for the visible area and a small scroll margin load initially. The rest load as you scroll.
- The selected image retains its native resolution. History data, database format, settings and Quick Access are unchanged. Closing the window still exits the UI process.
- On a Windows runner with 5,000 synthetic entries and 20 images on the first page, time from the open command to a responsive window fell from 337 to 208 ms (median of five reopens). Your results may vary.
- Install over 0.5.6 and re-enable the plugin in AppShelf. Check history startup, scrolling and image preview.
