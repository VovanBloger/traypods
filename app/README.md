# TrayPods для Windows · 0.1.7

Здесь находится исходный код общедоступной программы. Обычному пользователю достаточно [скачать TrayPods.exe](https://github.com/VovanBloger/traypods/releases/download/v0.1.7/TrayPods.exe). За установку и использование платить не нужно.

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

По умолчанию результат лежит в `desktop\target\release\TrayPods.exe`. При заданном `CARGO_TARGET_DIR` используйте каталог из этой переменной. Размер и контрольная сумма самостоятельной сборки могут зависеть от компилятора и компоновщика. Хеш опубликованного файла приведён [в релизе](https://github.com/VovanBloger/traypods/releases/tag/v0.1.7).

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
| Системные функции и ресурсы EXE | [src/](src), [build.rs](desktop/build.rs), [checks/resources.rs](checks/resources.rs) |

Выпускная сборка использует Rust с `no_std`, `alloc` и Windows API. Видеоролики демонстрационного сайта в EXE не входят. Для обычной проверки достаточно стандартных тестов. Часть диагностических тестов помечена `#[ignore]` и может требовать подключённого оборудования или специального окружения.

Отдельный тест с синтетическими устройствами измеряет время от события до подготовки меню. Приложение не переключает реальный звук в этом тесте. Из `desktop` выполните

```powershell
$env:TRAYPODS_PREVIEW = (Get-Location).Path
cargo +stable-x86_64-pc-windows-gnu test --release --locked app::tray_tests::timing::menu_signal_latency -- --ignored --exact --test-threads=1
Import-Csv .\menu-signal.csv | Select-Object -First 5
```

Столбец `menu_ready_us` содержит микросекунды. Результат зависит от нагрузки и компьютера.

## Условия использования

Исходный код TrayPods распространяется по [лицензии MIT](LICENSE). Сохраните её и [уведомления о зависимостях](THIRD-PARTY-NOTICES.txt) при распространении. Названия моделей и товарные знаки принадлежат своим владельцам.
