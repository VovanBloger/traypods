# TrayPods для Windows · 0.1.9

Здесь находится исходный код общедоступной программы. Обычному пользователю достаточно [скачать TrayPods.exe](https://github.com/VovanBloger/traypods/releases/download/v0.1.9/TrayPods.exe). За установку и использование платить не нужно.

## Сборка

Нужны 64-разрядная Windows, Rust с Cargo для `x86_64-pc-windows-gnu` и средства компоновки MinGW-w64 для x64 (в том числе `gcc` и `dlltool`). Проверено с Rust 1.101.0. Для первого запуска Cargo потребуется загрузить зависимости из `Cargo.lock`. Собирайте из каталога `desktop` вместе с соседними каталогами и файлами.

В PowerShell из этой папки выполните

```powershell
Set-Location .\desktop
rustup toolchain install stable-x86_64-pc-windows-gnu
cargo +stable-x86_64-pc-windows-gnu test --locked -- --test-threads=1
cargo +stable-x86_64-pc-windows-gnu build --locked --release
Get-FileHash .\target\release\TrayPods.exe -Algorithm SHA256
```

По умолчанию результат лежит в `desktop\target\release\TrayPods.exe`. При заданном `CARGO_TARGET_DIR` используйте каталог из этой переменной. Размер и контрольная сумма самостоятельной сборки могут зависеть от компилятора и компоновщика. Хеш опубликованного файла приведён [в релизе](https://github.com/VovanBloger/traypods/releases/tag/v0.1.9).

В стандартную сборку входит контроллер [Мини 2](../MINI2.md). Профиль считывается из папки EXE во время запуска. Он не участвует в сборке и не распространяется с релизом. Обычные тесты используют синтетические данные и локальный имитатор ADB на `127.0.0.1` со свободным портом. Для проверки независимости остального кода можно выполнить `cargo +stable-x86_64-pc-windows-gnu test --locked --no-default-features -- --test-threads=1`. Специальные тесты с реальными устройствами запускайте только по одному после чтения исходников. Не кладите настоящие INI в репозиторий или в каталог тестов.

Чтобы увидеть карточку без подключения устройства, закройте уже запущенный экземпляр TrayPods. Выполните одну команду и дождитесь окончания показа перед следующей.

```powershell
.\target\release\TrayPods.exe --demo
.\target\release\TrayPods.exe --demo-pro
.\target\release\TrayPods.exe --demo-vault
.\target\release\TrayPods.exe --demo-mini
.\target\release\TrayPods.exe --demo-max
```

## Как устроено приложение

| Часть | Файлы |
| --- | --- |
| Главный цикл и события Windows | [app.rs](desktop/src/app.rs), [events.rs](desktop/src/events.rs) |
| Обнаружение аудиовыходов и модели | [devices.rs](desktop/src/devices.rs), [models.rs](desktop/src/models.rs) |
| Отрисовка устройств кодом | [mesh.rs](desktop/src/mesh.rs) и [mesh/](desktop/src/mesh) |
| Карточки и громкость | [card.rs](desktop/src/card.rs), [island.rs](desktop/src/island.rs) |
| Меню и настройки | [tray_menu.rs](desktop/src/tray_menu.rs), [prefs.rs](desktop/src/prefs.rs) |
| Профиль Мини 2, меню и подключение | [profile.rs](desktop/src/profile.rs), [mini.rs](desktop/src/mini.rs), [mini_ui.rs](desktop/src/mini_ui.rs), [control.rs](src/control.rs) |
| Опознание колонки, ADB и короткий буфер | [station.rs](src/station.rs), [adb.rs](src/adb.rs), [player.rs](src/player.rs), [radio/](radio/) |
| Системные функции и ресурсы EXE | [src/](src), [build.rs](desktop/build.rs), [checks/resources.rs](checks/resources.rs) |

Выпускная сборка использует Rust с `no_std`, `alloc` и Windows API. Видеоролики демонстрационного сайта в EXE не входят. Для обычной проверки достаточно стандартных тестов. Часть диагностических тестов помечена `#[ignore]` и может требовать подключённого оборудования или специального окружения.

Отдельный тест с синтетическими устройствами измеряет время от события до подготовки меню. Приложение не переключает реальный звук в этом тесте. Из `desktop` выполните

```powershell
$env:TRAYPODS_PREVIEW = (Get-Location).Path
cargo +stable-x86_64-pc-windows-gnu test --release --locked app::tray_tests::timing::menu_signal_latency -- --ignored --exact --test-threads=1
Import-Csv .\menu-signal.csv | Select-Object -First 5
```

Столбец `menu_ready_us` содержит микросекунды. Результат зависит от нагрузки и компьютера.

## Измерения 0.1.9

На одном ПК с Windows x64 запускали выпускной EXE на отдельном рабочем столе три раза по шесть секунд. Без `Mini2.ini` и дополнительных моделей, с закрытым меню и отключённым автовыбором. Каждые 200 мс считывали `PROCESS_MEMORY_COUNTERS_EX2`. По всем отсчётам после первых двух секунд каждого запуска медиана собственной физической памяти составила **2,09 МиБ**, рабочего набора с общими страницами Windows — **16,44 МиБ**. С открытой карточкой или активным контроллером показатели меняются. Дополнительные процессы, включая сервер ADB, здесь не учитываются.

В тесте выше за 100 открытий меню медиана составила **5,28 мс**, 95-й процентиль — **5,90 мс**. Это время подготовки меню с синтетическими устройствами, до показа кадра на экране. Замеры выполнялись отдельно от предыдущих версий. Условия и длительность запусков различаются.

## Измерения 0.1.8

На одном ПК с Windows x64 по очереди запускали 0.1.7, 0.1.8 и 0.1.8 с пятью [примерами](examples/). Для каждого варианта провели три запуска по 18 секунд в трее на отдельном рабочем столе, без открытого меню и без автовыбора выхода. Порядок меняли. Каждые 200 мс читали [PROCESS_MEMORY_COUNTERS_EX2](https://learn.microsoft.com/en-us/windows/win32/api/psapi/ns-psapi-process_memory_counters_ex2). Брали медиану всех наблюдений после первых шести секунд каждого запуска.

| Приложение | EXE | Собственная физическая память | Рабочий набор с общими страницами |
| --- | ---: | ---: | ---: |
| 0.1.7 | 257,5 КиБ | 2,13 МиБ | 16,42 МиБ |
| 0.1.8 | 268 КиБ | 2,22 МиБ | 16,59 МиБ |
| 0.1.8 с пятью примерами | 268 КиБ | 2,16 МиБ | 16,48 МиБ |

Разница в показаниях памяти сравнима с разбросом между запусками. Отрисовка открытой карточки требует дополнительной памяти. В описанном выше тесте подготовки меню результат 0.1.8 составил 6,03 мс по медиане и 6,88 мс на 95-м процентиле. Подключение по Bluetooth и ожидание вывода кадра не учитывались.

## Что входит в модель

[model_file.rs](desktop/src/model_file.rs) проверяет текст и ограничения. [catalog.rs](desktop/src/catalog.rs) один раз читает локальные файлы. [mesh/community.rs](desktop/src/mesh/community.rs) рисует форму тем же способом для обеих платформ. Палитра сохраняется по аудиовыходу. Никто из авторов моделей не должен менять приложение, его интерфейс и эти модули. [Примеры](examples/) содержат только текстовые данные.

### Сборка предпросмотра сайта

Понадобятся цель WebAssembly для Rust и Node.js 22 или новее. Ни то ни другое не требуется владельцу устройства для работы в браузере и запуска EXE. В папке `app` выполните

```powershell
rustup target add wasm32-unknown-unknown
rustc --edition 2021 --target wasm32-unknown-unknown --crate-type=cdylib -C panic=abort -C opt-level=z -C lto=fat -C codegen-units=1 -C strip=symbols desktop/src/studio.rs -o ../model.wasm
node preview/check.mjs ../model.wasm
```

Чтобы сравнить отрисовку, из `desktop` задайте `$env:TRAYPODS_PREVIEW` равной абсолютному пути отдельной существующей папки и выполните

```powershell
cargo +stable-x86_64-pc-windows-gnu test --locked --release model_file::tests::cross_platform_frames -- --ignored --exact
node ../preview/check.mjs ../../model.wasm $env:TRAYPODS_PREVIEW
```

Проверка сопоставляет 20 кадров. Она не использует звуковые выходы компьютера. Для разработки сайта откройте репозиторий через локальный HTTP-сервер, чтобы браузер мог загрузить модуль и примеры.

## Условия использования

Исходный код TrayPods распространяется по [лицензии MIT](LICENSE). Сохраните её и [уведомления о зависимостях](THIRD-PARTY-NOTICES.txt) при распространении. Названия моделей и товарные знаки принадлежат своим владельцам.
