# Детальные модели TrayPods

[Открыть каталог](https://vovanbloger.github.io/traypods/catalog/) · [Скачать данные 0.1.14](https://github.com/VovanBloger/traypods/tree/a4c5059ca8f836451c4b0204fae43345b8eba502/devices/v2) · [Стандарт TPD2](https://github.com/VovanBloger/traypods/tree/a4c5059ca8f836451c4b0204fae43345b8eba502/devices/v2/STANDARD.md)

Для одной пользовательской модели достаточно [текстового шаблона](../../MODELS.md). Этот каталог нужен тем, кто воспроизводит выпуск или готовит детальную геометрию для проверки. TrayPods для Windows работает без Node.js.

## Что находится в исходниках

- [catalogue.mjs](catalogue.mjs) задаёт начальный ракурс, наклон, ход поворота, функцию построения и выбранную для витрины палитру. Например, [headphones.mjs](headphones.mjs) и [nothing.mjs](nothing.mjs) задают форму деталей. [sources.json](sources.json) содержит ссылки для визуальной сверки. Фотографии производителей в файлы моделей не входят.
- [loft.mjs](loft.mjs) строит поверхности по сечениям. [occlusion.mjs](occlusion.mjs) вычисляет затенение соседними деталями при подготовке файла. [palettes.mjs](palettes.mjs) и текстовые определения задают варианты отделки.
- [preview.mjs](preview.mjs) записывает геометрию и по желанию выдаёт листы для визуальной проверки. [index.mjs](index.mjs) формирует проверяемый индекс. Клиент Windows получает только [список](../../app/desktop/src/library/devices.txt) разрешённых кодов, названий, размеров и хешей.
- [Проверка файла](../../app/desktop/src/model_file.rs), [геометрия, материалы и свет](../../app/desktop/src/mesh/detail.rs) общие для Windows и WebAssembly. [Браузерный модуль](../../app/desktop/src/studio.rs) позволяет менять ракурс, а [галерея](../../catalog/) рисует устройства в отдельном обработчике.
- [gallery.mjs](gallery.mjs) упаковывает каталог для сайта. `catalog/models.dat` сжат gzip. Программа Windows этот файл не загружает. Она получает только нужные `.traypods` или базовые `.tpmesh`.

## Воспроизведение 0.1.14

Проверено с Node.js 24.19.0. Для генератора достаточно встроенных модулей Node.js. Запускайте из корня основного репозитория. Для исходных 150 устройств потребуется каталог `devices/v1` из [зафиксированной ревизии](https://github.com/VovanBloger/traypods/tree/0750fdee1ec5648582c091318b96cd9b95104156/devices/v1). Новые 11 текстовых заголовков находятся в [metadata/](metadata/). Обе группы используют один генератор. Окончания строк исходников должны быть LF.

```powershell
$lab = Join-Path ([IO.Path]::GetTempPath()) ("traypods-assets-" + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $lab, "$lab/raw", "$lab/proof" | Out-Null
git clone --quiet --single-branch --branch model-packs https://github.com/VovanBloger/traypods.git "$lab/data"
if ($LASTEXITCODE) { throw 'Не удалось получить данные' }
git -C "$lab/data" checkout --quiet --detach 0750fdee1ec5648582c091318b96cd9b95104156
if ($LASTEXITCODE) { throw 'Не найдена исходная ревизия' }
$v1 = "$lab/data/devices/v1"
node tools/detail/preview.mjs "$v1" "$lab/raw" model.wasm "$lab/proof" '.' n
if ($LASTEXITCODE) { throw 'Ошибка геометрии' }
node tools/detail/index.mjs "$v1" "$lab/raw" "$lab/v2"
if ($LASTEXITCODE) { throw 'Ошибка индекса' }
node tools/device-index.mjs "$lab/v2/index.json" --check
if ($LASTEXITCODE) { throw 'Не совпали контрольные суммы или имена' }
node tools/detail/check.mjs "$lab/v2" model.wasm
if ($LASTEXITCODE) { throw 'Ошибка отрисовки' }
```

Команда `preview.mjs` принимает папку v1, папку результата, путь к WASM, папку для PNG, регулярное выражение для кодов моделей и необязательные флаги. Флаг `n` пропускает PNG, `l` увеличивает иллюстрации, `q` пропускает часть вычислений для чернового просмотра. Для релиза не используйте `q`.

Для проверки отдельного устройства и подготовки автономной галереи выполните следующие команды. Вторая команда пересоберёт `catalog/models.dat` в рабочей копии и сохранит единый HTML в папке проверки.

```powershell
node tools/detail/preview.mjs "$v1" "$lab/raw" model.wasm "$lab/proof" '^yandex-station-bork$' l
node tools/detail/gallery.mjs "$lab/v2" "$lab/TrayPods.html"
```

Откройте автономный HTML в актуальном браузере с поддержкой WebAssembly и DecompressionStream. [Сборка WASM из Rust](../../app/README.md) и [проверка на Windows](../../app/MODEL_PACKS.md) описаны отдельно.

## Перед добавлением устройства

1. Сверьте форму спереди, сбоку и сзади, фирменные детали и цвета. Сохраните источник в `sources.json`. Точные имена аудиовыходов проверяйте отдельно. Общее имя звуковой карты не подходит для автоматической привязки.
2. Повторно используйте одну геометрию для всех расцветок. Проверьте значки, светлый и тёмный фон, края при повороте, каналы микрофонов и ручную привязку.
3. Имена файлов выводятся только из кода модели. Уберите строки `local` и личные сведения. Не добавляйте исполняемые сценарии, команды устройств и внешние ссылки в модель.
4. Сверьте содержимое индекса с изменениями в исходниках. Обновляйте привязку к ревизии и SHA-256 только после проверки опубликованных данных. [Порядок проверки](../../app/MODEL_PACKS.md) охватывает и новое подключение, и повторное использование файлов с диска.
