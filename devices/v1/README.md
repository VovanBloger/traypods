# Устройства TrayPods

74 модели наушников и гарнитур · 50 моделей акустики · 26 моделей микрофонов

![Примеры устройств и расцветок](preview/cover.png)

**В одном файле все цвета модели.** Скачивайте только нужные устройства. В каталоге 431 вариант отделки. Общий объём самих рисунков составляет 99 312 байт. Превью служат только для просмотра на GitHub.

[Как пользоваться](#установка) · [Стандарт](STANDARD.md) · [Индекс](index.json) · [Схема](schema.json) · [Добавить устройство](https://vovanbloger.github.io/traypods/#models)

## Выбор модели

| Раздел | Устройства | Расцветки | Иллюстрации |
| --- | ---: | ---: | --- |
| [Полноразмерные и накладные наушники](#headphones) | 30 | 79 | [Посмотреть](preview/headphones.png) |
| [Игровые гарнитуры](#gaming) | 12 | 25 | [Посмотреть](preview/gaming.png) |
| [Вкладыши и внутриканальные наушники](#earbuds) | 32 | 93 | [Посмотреть](preview/earbuds.png) |
| [Умные колонки](#smart) | 12 | 55 | [Посмотреть](preview/smart.png) |
| [Портативные колонки и домашняя акустика](#portable) | 24 | 100 | [Посмотреть](preview/portable.png) |
| [Акустика для ПК и студийные мониторы](#desktop) | 14 | 23 | [Посмотреть](preview/desktop.png) |
| [Микрофоны](#microphone) | 26 | 56 | [Посмотреть](preview/microphone.png) |

## Установка

1. Нажмите название модели в таблице. На открывшейся странице файла используйте **Download raw file**. Сохраните файл с расширением `.traypods` рядом с запущенным `TrayPods.exe`. Если файл уже есть, сохраните прежний вариант отдельно.
2. Откройте меню в трее, выберите **Закрыть приложение** и снова запустите TrayPods. В версии 0.1.13 клиент просматривает до 32 файлов за запуск.
3. Нажмите правой кнопкой на нужный выход в меню TrayPods. Если в файле есть варианты расцветки, выберите свой. Отдельный значок для каждого цвета не нужен.

Поиск по странице открывается сочетанием **Ctrl + F**. Если файл открывается как текст, используйте кнопку скачивания GitHub. Обычное сохранение страницы браузером может добавить расширение `.txt` или `.html`.

### Как понять столбец «Привязка»

- **По имени** — полное совпадение названия выхода с одним из имён в файле без учёта регистра. Это возможные варианты. Конкретный драйвер Windows может использовать другое имя.
- **Вручную** — у проводной акустики и аналоговых наушников Windows обычно показывает звуковую карту. В [мастере](https://vovanbloger.github.io/traypods/#models) укажите точное имя выхода и сохраните локальную копию. При замене наушников в том же гнезде картинка останется привязана к гнезду.
- **Выход на наушники** — используйте, если микрофон предоставляет отдельный аудиовыход для мониторинга.
- **Иллюстрация** — в версии 0.1.13 нет карточек для устройств, которые Windows видит только как вход. Эти модели можно рассмотреть в мастере.

Если два файла совпали с одним именем, оставьте рядом с EXE одну версию. Для встроенных образов действуют [правила приоритета приложения](https://github.com/VovanBloger/traypods/blob/main/MODELS.md). В 0.1.13 имена «Станция Мини 3» и «Станция Мини 3 Про» могут открывать встроенную Мини 2. Исправление проверяется в экспериментальном клиенте. В опубликованной 0.1.13 нет автозагрузки из этого каталога.

<a id="headphones"></a>

## Полноразмерные и накладные наушники

[Посмотреть все модели раздела](preview/headphones.png) · [К списку разделов](#выбор-модели)

| Файл | Расцветки | Привязка | Описание устройства |
| --- | --- | --- | --- |
| [Sony WH-1000XM4](models/sony-wh-1000xm4.traypods) | Чёрный, Серебристый, Тёмно-синий | По имени | [sony.com](https://www.sony.com/en-qa/electronics/headband-headphones/wh-1000xm4/buy) |
| [Sony WH-1000XM5](models/sony-wh-1000xm5.traypods) | Чёрный, Платиновое серебро, Тёмно-синий, Дымчато-розовый | По имени | [sony.com](https://www.sony.com/en-ae/electronics/headband-headphones/wh-1000xm5) |
| [Sony WH-1000XM6](models/sony-wh-1000xm6.traypods) | Чёрный, Серебристый, Тёмно-синий, Песочно-розовый | По имени | [sony.com](https://www.sony.com/ug/headphones/products/wh-1000xm6/developer-interview) |
| [Sony WH-CH520](models/sony-wh-ch520.traypods) | Графит, Белый, Синий, Бежевый, Розовый, Жёлтый | По имени | [sony.com](https://www.sony.com/za/headphones/products/wh-ch520) |
| [Sony WH-CH720N](models/sony-wh-ch720n.traypods) | Чёрный, Светлый, Синий, Розовый | По имени | [electronics.sony.com](https://electronics.sony.com/audio/headphones/headband/p/whch720n-w) |
| [Sony ULT WEAR](models/sony-ult-wear.traypods) | Графит, Светлый, Лесной серый | По имени | [sony.com](https://www.sony.com/en-ae/headphones/products/ult-wear) |
| [Bose QuietComfort Ultra Headphones](models/bose-qc-ultra.traypods) | Графит, Дымчато-белый | По имени | [bose.com](https://www.bose.com/p/headphones/bose-quietcomfort-ultra-headphones/QCUH-HEADPHONEARN.html) |
| [Bose QuietComfort 45](models/bose-qc45.traypods) | Чёрный, Серебристый | По имени | [bose.com](https://www.bose.com/pressroom/bose-introduces-quietcomfort-45) |
| [Bose Noise Cancelling Headphones 700](models/bose-nc700.traypods) | Чёрный, Серебристый | По имени | [bose.com](https://www.bose.com/pressroom/bose-new-era-headphones) |
| [Sennheiser Momentum 4 Wireless](models/sennheiser-momentum-4.traypods) | Чёрный, Белый, Тёмно-синий, Чёрный с медью | По имени | [us.sennheiser-hearing.com](https://us.sennheiser-hearing.com/collections/black/products/momentum-4-wireless) |
| [Sennheiser HD 560S](models/sennheiser-hd-560s.traypods) | Чёрный | Вручную | [global.sennheiser-hearing.com](https://global.sennheiser-hearing.com/products/hd-560s) |
| [Sennheiser HD 600](models/sennheiser-hd-600.traypods) | Серый | Вручную | [us.sennheiser-hearing.com](https://us.sennheiser-hearing.com/collections/hd-series-headphones/products/hd-600) |
| [Marshall Major IV](models/marshall-major-iv.traypods) | Чёрный, Коричневый | По имени | [marshall.com](https://www.marshall.com/us/en/product/major-iv) |
| [Marshall Major V](models/marshall-major-v.traypods) | Чёрный, Кремовый, Коричневый, Тёмно-синий | По имени | [marshall.com](https://www.marshall.com/gb/en/product/major-v) |
| [JBL Tune 520BT](models/jbl-tune-520bt.traypods) | Графит, Белый, Синий, Сиреневый | По имени | [global.jbl.com](https://global.jbl.com/on-ear-headphones/TUNE520BT.html) |
| [JBL Tune 720BT](models/jbl-tune-720bt.traypods) | Чёрный, Белый, Синий, Сиреневый | По имени | [global.jbl.com](https://global.jbl.com/over-ear-headphones/TUNE720BT.html) |
| [JBL Tune 770NC](models/jbl-tune-770nc.traypods) | Графит, Белый, Синий, Сиреневый | По имени | [jbl.com](https://www.jbl.com/TUNE770NC.html) |
| [Soundcore Life Q30](models/soundcore-life-q30.traypods) | Чёрный, Тёмно-синий, Розовый | По имени | [soundcore.com](https://www.soundcore.com/eu/products/a3028011) |
| [Soundcore Space One](models/soundcore-space-one.traypods) | Графит, Бежевый, Небесно-голубой | По имени | [soundcore.com](https://www.soundcore.com/products/space-one-a3035011) |
| [Soundcore Q20i](models/soundcore-q20i.traypods) | Чёрный, Синий, Светлый | По имени | [soundcore.com](https://www.soundcore.com/products/q20i-a3004z31) |
| [UGREEN HiTune Max5c](models/ugreen-hitune-max5c.traypods) | Чёрный, Бежевый | По имени | [hi-tech.ua](https://hi-tech.ua/en/article/ugreen-hitune-max5c-headphone-review/) |
| [UGREEN HiTune Studio Pro](models/ugreen-hitune-studio-pro.traypods) | Графит, Светлый | По имени | [ixbt.com](https://www.ixbt.com/live/digs/obzor-naushnikov-ugreen-studio-pro-10-minut-zaryadki-5-chasov-muzyki.html) |
| [Baseus Bowie D05](models/baseus-bowie-d05.traypods) | Графит, Светлый | По имени | [baseus.com](https://www.baseus.com/products/bowie-d05-wireless-headphone-mkt-cpc) |
| [Baseus EH10 NC](models/baseus-eh10-nc.traypods) | Графит, Белый | По имени | [eu.baseus.com](https://eu.baseus.com/products/bass-eh10-nc-wireless-noise-cancelling-headphones) |
| [FiiO EH11](models/fiio-eh11.traypods) | Орех, Оранжевые амбушюры | По имени | [fiio.com](https://fiio.com/EH11) |
| [Audio-Technica ATH-M50x](models/audio-technica-ath-m50x.traypods) | Чёрный, Белый | Вручную | [rtings.com](https://www.rtings.com/headphones/reviews/audio-technica/ath-m50x) |
| [Sony MDR-7506](models/sony-mdr-7506.traypods) | Чёрный | Вручную | [electronics.sony.com](https://electronics.sony.com/audio/headphones/all-headphones/p/mdr7506) |
| [Beyerdynamic DT 770 PRO](models/beyerdynamic-dt-770-pro.traypods) | Серый велюр | Вручную | [global.beyerdynamic.com](https://global.beyerdynamic.com/p/dt-770-pro) |
| [Beyerdynamic DT 990 PRO](models/beyerdynamic-dt-990-pro.traypods) | Серый велюр | Вручную | [global.beyerdynamic.com](https://global.beyerdynamic.com/p/dt-990-pro) |
| [AKG K92](models/akg-k92.traypods) | Чёрный с золотом | Вручную | [global.akg.com](https://global.akg.com/K92.html) |

<a id="gaming"></a>

## Игровые гарнитуры

[Посмотреть все модели раздела](preview/gaming.png) · [К списку разделов](#выбор-модели)

| Файл | Расцветки | Привязка | Описание устройства |
| --- | --- | --- | --- |
| [HyperX Cloud II](models/hyperx-cloud-ii.traypods) | Чёрно-красный, Графит | По имени | [hyperx.com](https://hyperx.com/products/hyperx-cloud-ii) |
| [HyperX Cloud III](models/hyperx-cloud-iii.traypods) | Чёрно-красный, Чёрный | По имени | [row.hyperx.com](https://row.hyperx.com/products/hyperx-cloud-iii-Wired-gaming-headset) |
| [HyperX Cloud Alpha](models/hyperx-cloud-alpha.traypods) | Чёрно-красный | По имени | [hyperx.com](https://hyperx.com/products/hyperx-cloud-alpha) |
| [Razer BlackShark V2 Pro](models/razer-blackshark-v2-pro.traypods) | Графит, Белый | По имени | [razer.com](https://www.razer.com/ap-en/gaming-headsets/razer-blackshark-v2-pro) |
| [Razer BlackShark V2 X](models/razer-blackshark-v2-x.traypods) | Чёрный, Белый | Вручную | [razer.com](https://www.razer.com/gaming-headsets/razer-blackshark-v2-x/RZ04-03240100-R3U1) |
| [Razer Kraken X](models/razer-kraken-x.traypods) | Чёрный | Вручную | [razer.com](https://www.razer.com/newsroom/press-releases/the-kraken-x-offers-ultra-light-comfort-for-all-day-gaming) |
| [Logitech G PRO X](models/logitech-g-pro-x.traypods) | Чёрный | По имени | [logitechg.com](https://www.logitechg.com/en-us/shop/p/pro-x-wireless-headset.981-000906) |
| [Logitech G PRO X 2 LIGHTSPEED](models/logitech-g-pro-x-2.traypods) | Чёрный, Белый, Розовый | По имени | [logitechg.com](https://www.logitechg.com/en-eu/shop/p/pro-x-2-wireless-headset) |
| [Logitech G435](models/logitech-g435.traypods) | Чёрный, Белый, Синий | По имени | [logitechg.com](https://www.logitechg.com/en-us/shop/p/g435-wireless-bluetooth-gaming-headset.981-001073) |
| [Logitech G733 LIGHTSPEED](models/logitech-g733.traypods) | Чёрный, Белый, Сиреневый, Синий | По имени | [logitechg.com](https://www.logitechg.com/en-us/shop/p/g733-rgb-wireless-headset.981-000942) |
| [SteelSeries Arctis Nova 7](models/steelseries-arctis-nova-7.traypods) | Чёрный, Белый | По имени | [steelseries.com](https://steelseries.com/press/121-steelseries-introduces-arctis-nova-7-heir-one-best-selling-gaming-headsets) |
| [SteelSeries Arctis Nova Pro Wireless](models/steelseries-arctis-nova-pro-wireless.traypods) | Графит, Белый | По имени | [steelseries.com](https://steelseries.com/gaming-headsets/arctis-nova-pro) |

<a id="earbuds"></a>

## Вкладыши и внутриканальные наушники

[Посмотреть все модели раздела](preview/earbuds.png) · [К списку разделов](#выбор-модели)

| Файл | Расцветки | Привязка | Описание устройства |
| --- | --- | --- | --- |
| [Samsung Galaxy Buds2 Pro](models/samsung-galaxy-buds2-pro.traypods) | Графит, Белый, Фиолетовый | По имени | [samsung.com](https://www.samsung.com/ca/business/audio-sound/galaxy-buds/galaxy-buds2-pro-graphite-sm-r510nzaaxac/) |
| [Samsung Galaxy Buds FE](models/samsung-galaxy-buds-fe.traypods) | Чёрный, Белый | По имени | [samsung.com](https://www.samsung.com/us/app/mobile-audio/galaxy-buds-fe/) |
| [Samsung Galaxy Buds Live](models/samsung-galaxy-buds-live.traypods) | Бронзовый, Графит, Белый | По имени | [samsung.com](https://www.samsung.com/ca/business/audio-sound/galaxy-buds/galaxy-buds-live-r180-sm-r180nzwaxac/) |
| [Samsung Galaxy Buds3 Pro](models/samsung-galaxy-buds3-pro.traypods) | Серебристый, Белый | По имени | [samsung.com](https://www.samsung.com/ph/audio-sound/galaxy-buds/galaxy-buds3-pro-silver-sm-r630nzaaasa/) |
| [Sony WF-1000XM5](models/sony-wf-1000xm5.traypods) | Чёрный, Серебристый, Розовый | По имени | [electronics.sony.com](https://electronics.sony.com/audio/headphones/truly-wireless-earbuds/p/wf1000xm5-s) |
| [Sony WF-C700N](models/sony-wf-c700n.traypods) | Графит, Белый, Шалфей, Сиреневый | По имени | [electronics.sony.com](https://electronics.sony.com/audio/headphones/truly-wireless-earbuds/p/wfc700n-w) |
| [JBL Wave Buds](models/jbl-wave-buds.traypods) | Чёрный, Белый, Бежевый, Синий | По имени | [global.jbl.com](https://global.jbl.com/wireless-earbuds/WAVE-BUDS.html) |
| [JBL Wave Beam](models/jbl-wave-beam.traypods) | Графит, Белый, Синий, Бежевый | По имени | [global.jbl.com](https://global.jbl.com/earbuds/WAVE-BEAM.html) |
| [JBL Tune Flex](models/jbl-tune-flex.traypods) | Графит, Белый, Синий | По имени | [global.jbl.com](https://global.jbl.com/wireless-earbuds/TUNE-FLEX.html) |
| [Huawei FreeBuds SE 2](models/huawei-freebuds-se-2.traypods) | Белый, Голубой | По имени | [consumer.huawei.com](https://consumer.huawei.com/en/headphones/freebuds-se-2/) |
| [Huawei FreeBuds 6i](models/huawei-freebuds-6i.traypods) | Белый, Графит, Сиреневый | По имени | [consumer.huawei.com](https://consumer.huawei.com/en/headphones/freebuds6i/) |
| [Huawei FreeBuds 7i](models/huawei-freebuds-7i.traypods) | Белый, Графит, Розовый | По имени | [consumer.huawei.com](https://consumer.huawei.com/sg/headphones/freebuds7i/) |
| [Huawei FreeBuds Pro 3](models/huawei-freebuds-pro-3.traypods) | Серебристый, Белый, Зелёный | По имени | [consumer.huawei.com](https://consumer.huawei.com/uk/headphones/freebuds-pro-3/buy/) |
| [Huawei FreeClip](models/huawei-freeclip.traypods) | Фиолетовый, Графит | По имени | [consumer.huawei.com](https://consumer.huawei.com/sa-en/headphones/freeclip/) |
| [Xiaomi Redmi Buds 5](models/xiaomi-redmi-buds-5.traypods) | Белый, Чёрный, Голубой | По имени | [mi.com](https://www.mi.com/global/product/redmi-buds-5/) |
| [Xiaomi Redmi Buds 6 Play](models/xiaomi-redmi-buds-6-play.traypods) | Белый, Графит, Розовый, Синий | По имени | [mi.com](https://www.mi.com/global/product/redmi-buds-6-play/) |
| [Xiaomi Redmi Buds 6 Lite](models/xiaomi-redmi-buds-6-lite.traypods) | Графит, Белый, Голубой | По имени | [mi.com](https://www.mi.com/ae-en/product/redmi-buds-6-lite/) |
| [Xiaomi Redmi Buds 6](models/xiaomi-redmi-buds-6.traypods) | Белый, Графит, Зелёный | По имени | [mi.com](https://www.mi.com/sa-en/product/redmi-buds-6/specs/) |
| [Xiaomi Redmi Buds 8 Pro](models/xiaomi-redmi-buds-8-pro.traypods) | Ледяной голубой, Графит, Белый | По имени | [mi.com](https://www.mi.com/uk/product/redmi-buds-8-pro/) |
| [Soundcore Liberty 4 NC](models/soundcore-liberty-4-nc.traypods) | Тёмно-синий, Чёрный, Белый, Розовый, Голубой | По имени | [soundcore.com](https://www.soundcore.com/products/liberty-4-nc-a3947z11) |
| [Soundcore P20i](models/soundcore-p20i.traypods) | Графит, Белый, Тёмно-синий, Розовый | По имени | [soundcore.com](https://www.soundcore.com/au/products/p20i) |
| [Soundcore K20i](models/soundcore-k20i.traypods) | Белый, Графит | По имени | [soundcore.com](https://www.soundcore.com/eu/products/a3994) |
| [realme Buds Air 7 Pro](models/realme-buds-air-7-pro.traypods) | Бежевый, Графит, Зелёный, Красный | По имени | [business-standard.com](https://www.business-standard.com/technology/tech-reviews/realme-buds-air-7-pro-review-feature-packed-wireless-earphones-on-budget-125061800332_1.html) |
| [realme Buds Air 8](models/realme-buds-air-8.traypods) | Серый, Золотой, Фиолетовый | По имени | [gadgets360.com](https://www.gadgets360.com/audio/reviews/realme-buds-air-8-review-10932434) |
| [QCY T13](models/qcy-t13.traypods) | Белый, Чёрный | По имени | [qcy.com](https://www.qcy.com/products/qcy-t13-wireless-earphones) |
| [QCY MeloBuds Pro](models/qcy-melobuds-pro.traypods) | Чёрный, Бежевый | По имени | [qcy.com](https://www.qcy.com/products/qcy-melobuds-pro) |
| [Nothing Ear (a)](models/nothing-ear-a.traypods) | Жёлтый, Чёрный, Белый | По имени | [intl.nothing.tech](https://intl.nothing.tech/products/ear-a) |
| [CMF Buds Pro 2](models/cmf-buds-pro-2.traypods) | Оранжевый, Графит, Серебристый, Синий | По имени | [techradar.com](https://www.techradar.com/audio/earbuds-airpods/cmf-buds-pro-2-review) |
| [HONOR Choice Earbuds X5](models/honor-choice-earbuds-x5.traypods) | Белый | По имени | [honor.com](https://www.honor.com/uk/honor-choice/earbuds-x5/buy/) |
| [OnePlus Buds 3](models/oneplus-buds-3.traypods) | Голубой, Графит | По имени | [oneplus.com](https://www.oneplus.com/us/oneplus-buds-3) |
| [KZ ZSN Pro X](models/kz-zsn-pro-x.traypods) | Синий, Чёрный, Золотой | Вручную | [kzhifi.com](https://www.kzhifi.com/products/kz-zsn-pro-x/) |
| [Moondrop Chu II](models/moondrop-chu-ii.traypods) | Чёрный | Вручную | [moondroplab.com](https://moondroplab.com/en/products/chu-ii) |

<a id="smart"></a>

## Умные колонки

[Посмотреть все модели раздела](preview/smart.png) · [К списку разделов](#выбор-модели)

| Файл | Расцветки | Привязка | Описание устройства |
| --- | --- | --- | --- |
| [Яндекс Станция Лайт](models/yandex-station-light.traypods) | Бирюзовый, Фиолетовый, Красный, Жёлтый, Бежевый, Розовый | По имени | [alice.yandex.ru](https://alice.yandex.ru/support/ru/station/meet/characteristics-lite.html) |
| [Яндекс Станция Лайт 2](models/yandex-station-light-2.traypods) | Розовый, Фиолетовый, Голубой, Оранжевый, Зелёный, Чёрный | По имени | [alice.yandex.ru](https://alice.yandex.ru/station-lite-gen2) |
| [Яндекс Станция Миди](models/yandex-station-midi.traypods) | Изумрудный, Серый, Чёрный | По имени | [alice.yandex.ru](https://alice.yandex.ru/store/products/station-midi-100468) |
| [Яндекс Станция Мини 3](models/yandex-station-mini-3.traypods) | Лиловый, Чёрный, Серый, Бирюзовый | Мини 3¹ | [alice.yandex.ru](https://alice.yandex.ru/station-mini-gen3/) |
| [Яндекс Станция Мини 3 Про](models/yandex-station-mini-3-pro.traypods) | Синий, Чёрный, Серый, Зелёный | Мини 3¹ | [alice.yandex.ru](https://alice.yandex.ru/station-mini-gen3-pro) |
| [Яндекс Станция 2](models/yandex-station-2.traypods) | Антрацит, Песочный, Кобальт, Медный | По имени | [alice.yandex.ru](https://alice.yandex.ru/station-gen2) |
| [Яндекс Станция Дуо Макс](models/yandex-station-duo-max.traypods) | Бежевый, Чёрный, Красный | По имени | [alice.yandex.ru](https://alice.yandex.ru/store/products/station-duo-max-be-100487) |
| [VK Капсула Нео](models/vk-capsule-neo.traypods) | Голубой, Серый, Оранжевый, Зелёный, Чёрный | По имени | [eldorado.ru](https://www.eldorado.ru/blog/publications/kakuyu-kolonku-vk-vybrat-v-2024-godu-vk-kapsula-vk-kapsula-neo-i-vk-kapsula-mini-40222) |
| [VK Капсула Мини](models/vk-capsule-mini.traypods) | Морской синий, Розовый, Серый, Терракотовый, Чёрный, Хвойный | По имени | [eldorado.ru](https://www.eldorado.ru/blog/publications/kakuyu-kolonku-vk-vybrat-v-2024-godu-vk-kapsula-vk-kapsula-neo-i-vk-kapsula-mini-40222) |
| [SberBoom Mini 2](models/sber-boom-mini-2.traypods) | Электрический жёлтый, Титановый синий, Квантовый чёрный, Неоновый серый | По имени | [sberdevices.ru](https://sberdevices.ru/sberboom-mini2/) |
| [SberBoom Home](models/sber-boom-home.traypods) | Кирпичный, Светло-серый, Тёмно-серый, Зелёный, Синий | По имени | [sberdevices.ru](https://sberdevices.ru/shop/product/sberboom_home_gray/) |
| [SberBoom](models/sber-boom.traypods) | Чёрная материя, Туманный белый, Синий, Красный, Лунный серый | По имени | [sberdevices.ru](https://sberdevices.ru/help/sberboom/start/exterior/) |

¹ Для этих двух моделей в 0.1.13 действует ограничение из раздела [«Установка»](#установка).

<a id="portable"></a>

## Портативные колонки и домашняя акустика

[Посмотреть все модели раздела](preview/portable.png) · [К списку разделов](#выбор-модели)

| Файл | Расцветки | Привязка | Описание устройства |
| --- | --- | --- | --- |
| [JBL Go 3](models/jbl-go-3.traypods) | Чёрный, Синий, Красный, Розовый, Бирюзовый, Серый, Зелёный | По имени | [news.jbl.com](https://news.jbl.com/en-CEU/191031-hottest-sound-meets-coolest-design-jbl-presents-the-new-xtreme-3-go-3-and-clip-4-speakers/) |
| [JBL Go 4](models/jbl-go-4.traypods) | Синий, Красный, Чёрный, Белый, Фиолетовый, Розовый, Песочный, Оранжевый | По имени | [jbl.com](https://www.jbl.com/GO-4.html/) |
| [JBL Clip 4](models/jbl-clip-4.traypods) | Розовый, Чёрный, Синий, Красный, Серый, Бирюзовый, Белый | По имени | [jbl.com](https://www.jbl.com/JBLCLIP4BLKAM.html) |
| [JBL Clip 5](models/jbl-clip-5.traypods) | Синий, Красный, Чёрный, Белый, Фиолетовый, Розовый, Песочный, Оранжевый | По имени | [global.jbl.com](https://global.jbl.com/bluetooth-speakers/CLIP-5.html) |
| [JBL Flip 6](models/jbl-flip-6.traypods) | Чёрный, Синий, Красный, Розовый, Бирюзовый, Серый, Зелёный | По имени | [jbl.com](https://www.jbl.com/JBLFLIP6GRENAM.html) |
| [JBL Flip 7](models/jbl-flip-7.traypods) | Синий, Красный, Чёрный, Белый, Фиолетовый, Розовый, Песочный | По имени | [jbl.com](https://www.jbl.com/FLIP-7.html) |
| [JBL Charge 5](models/jbl-charge-5.traypods) | Красный, Чёрный, Синий, Розовый, Бирюзовый, Серый, Зелёный | По имени | [global.jbl.com](https://global.jbl.com/bluetooth-speakers/CHARGE5-.html) |
| [JBL Charge 6](models/jbl-charge-6.traypods) | Синий, Красный, Чёрный, Белый, Фиолетовый, Розовый, Песочный | По имени | [global.jbl.com](https://global.jbl.com/bluetooth-speakers/JBLCHARGE6BLK.html) |
| [JBL Xtreme 4](models/jbl-xtreme-4.traypods) | Чёрный, Синий | По имени | [jbl.com](https://www.jbl.com/XTREME-4.html) |
| [JBL Boombox 3](models/jbl-boombox-3.traypods) | Чёрный | По имени | [jbl.com](https://www.jbl.com/BOOMBOX-3-.html) |
| [JBL PartyBox 110](models/jbl-partybox-110.traypods) | Чёрный | По имени | [news.jbl.com](https://news.jbl.com/en-CEU/201914-jbl-partybox-710-and-partybox-110-light-up-the-party/) |
| [JBL PartyBox Encore Essential](models/jbl-partybox-encore-essential.traypods) | Чёрный | По имени | [global.jbl.com](https://global.jbl.com/party-speakers/PARTYBOX-ENCORE-ESSENTIAL-.html) |
| [Marshall Emberton II](models/marshall-emberton-ii.traypods) | Чёрный с латунью, Кремовый, Чёрный со сталью | По имени | [marshall.com](https://www.marshall.com/pr/en/product/emberton-ii) |
| [Marshall Willen](models/marshall-willen.traypods) | Кремовый, Чёрный с латунью | По имени | [marshall.com](https://www.marshall.com/cn/en/product/willen) |
| [Marshall Kilburn II](models/marshall-kilburn-ii.traypods) | Чёрный со сталью, Серый | По имени | [marshall.com](https://www.marshall.com/us/en/product/kilburn-ii) |
| [Marshall Acton III](models/marshall-acton-iii.traypods) | Чёрный с латунью, Кремовый, Коричневый, Тёмно-синий, Бордовый | По имени | [marshall.com](https://www.marshall.com/cw/en/product/acton-iii) |
| [Marshall Stanmore III](models/marshall-stanmore-iii.traypods) | Коричневый, Чёрный с латунью, Кремовый | По имени | [marshall.com](https://www.marshall.com/gb/en/product/stanmore-iii) |
| [Soundcore 2](models/soundcore-2.traypods) | Чёрный, Синий, Красный | По имени | [soundcore.com](https://www.soundcore.com/products/Soundcore-2) |
| [Soundcore Motion+](models/soundcore-motion-plus.traypods) | Чёрный, Синий, Красный | По имени | [soundcore.com](https://www.soundcore.com/eu/products/a3116011) |
| [Soundcore Boom 2](models/soundcore-boom-2.traypods) | Чёрный, Синий, Зелёный | По имени | [soundcore.com](https://www.soundcore.com/products/boom2-bluetooth-speaker-for-bass) |
| [Xiaomi Sound Pocket](models/xiaomi-sound-pocket.traypods) | Чёрный, Синий, Розовый | По имени | [mi.com](https://www.mi.com/ae-en/product/xiaomi-sound-pocket/) |
| [Xiaomi Sound Outdoor](models/xiaomi-sound-outdoor.traypods) | Чёрный, Синий, Красный | По имени | [mi.com](https://www.mi.com/global/product/xiaomi-sound-outdoor/) |
| [Sony SRS-XB100](models/sony-srs-xb100.traypods) | Оранжевый, Чёрный, Синий, Серый | По имени | [electronics.sony.com](https://electronics.sony.com/audio/speakers/wireless-speakers/p/srsxb100-h) |
| [Bose SoundLink Flex](models/bose-soundlink-flex.traypods) | Синий, Чёрный, Белый | По имени | [bose.com](https://www.bose.com/pressroom/soundlink-flex-bluetooth-speaker) |

<a id="desktop"></a>

## Акустика для ПК и студийные мониторы

[Посмотреть все модели раздела](preview/desktop.png) · [К списку разделов](#выбор-модели)

| Файл | Расцветки | Привязка | Описание устройства |
| --- | --- | --- | --- |
| [Edifier R1280T](models/edifier-r1280t.traypods) | Орех, Белый | Вручную | [us.edifier.com](https://us.edifier.com/products/r1280t) |
| [Edifier R1700BT](models/edifier-r1700bt.traypods) | Орех, Чёрный, Белый | По имени | [us.edifier.com](https://us.edifier.com/products/r1700bt) |
| [Edifier MR4](models/edifier-mr4.traypods) | Белый, Чёрный | Вручную | [us.edifier.com](https://us.edifier.com/products/mr4) |
| [Edifier D12](models/edifier-d12.traypods) | Орех, Белый | По имени | [us.edifier.com](https://us.edifier.com/products/d12) |
| [Defender Aurora S20](models/defender-aurora-s20.traypods) | Чёрный | Вручную | [defender.ru](https://defender.ru/en/product/aurora-s20) |
| [SVEN SPS-619](models/sven-sps-619.traypods) | Чёрный | Вручную | [sven.fi](https://www.sven.fi/en/catalog/multimedia_2.0/sps-619.htm) |
| [Creative Pebble V3](models/creative-pebble-v3.traypods) | Чёрный, Белый | По имени | [us.creative.com](https://us.creative.com/p/speakers/creative-pebble-v3) |
| [Logitech Z207](models/logitech-z207.traypods) | Чёрный, Белый | По имени | [logitech.com](https://www.logitech.com/en-us/shop/p/z207-stereo-speakers-bluetooth.980-001294) |
| [Logitech Z407](models/logitech-z407.traypods) | Графит | По имени | [logitech.com](https://www.logitech.com/blog/2020/10/15/dial-into-great-sound-with-the-new-z407-bluetooth-computer-speakers-with-subwoofer-and-wireless-control/) |
| [JBL 305P MkII](models/jbl-305p-mkii.traypods) | Чёрный | Вручную | [jblpro.com](https://jblpro.com/en/site_elements/305p-mkii-sell-sheet) |
| [Yamaha HS5](models/yamaha-hs5.traypods) | Чёрный, Белый | Вручную | [usa.yamaha.com](https://usa.yamaha.com/audio/music-audio-production/products/studio-monitors/hs-series/) |
| [KRK Rokit 5 G5](models/krk-rokit-5-g5.traypods) | Чёрный | Вручную | [krkmusic.com](https://www.krkmusic.com/products/rokit-5-generation-five-powered-studio-monitor) |
| [PreSonus Eris 3.5](models/presonus-eris-35.traypods) | Чёрный, Белый | Вручную | [presonus.com](https://www.presonus.com/products/eris-35-2nd-gen-pair) |
| [Mackie CR3-X](models/mackie-cr3-x.traypods) | Чёрный с зелёным | Вручную | [mackie.com](https://mackie.com/img/file_resources/CR-X_Series_OM.pdf) |

<a id="microphone"></a>

## Микрофоны

[Посмотреть все модели раздела](preview/microphone.png) · [К списку разделов](#выбор-модели)

| Файл | Расцветки | Привязка | Описание устройства |
| --- | --- | --- | --- |
| [FIFINE K669B](models/fifine-k669b.traypods) | Чёрный | Иллюстрация | [fifinemicrophone.com](https://fifinemicrophone.com/products/fifine-k669b-microphone) |
| [Blue Snowball iCE](models/blue-snowball-ice.traypods) | Белый, Чёрный | Иллюстрация | [logitechg.com](https://www.logitechg.com/en-gb/shop/p/snowball-ice-usb-microphone.988-000181) |
| [Blue Yeti](models/blue-yeti.traypods) | Серебристый, Чёрный, Белый, Синий, Красный | Выход на наушники | [logitechg.com](https://www.logitechg.com/en-us/shop/p/yeti-premium-usb-microphone.988-000100) |
| [Blue Yeti Nano](models/blue-yeti-nano.traypods) | Серый, Синий, Красный | Выход на наушники | [logitechg.com](https://www.logitechg.com/en-us/shop/p/yeti-nano-usb-microphone.988-000088) |
| [Razer Seiren Mini](models/razer-seiren-mini.traypods) | Чёрный, Белый, Розовый | Иллюстрация | [razer.com](https://www.razer.com/streaming-microphones/razer-seiren-mini/) |
| [Razer Seiren V3 Mini](models/razer-seiren-v3-mini.traypods) | Чёрный, Белый, Розовый | Иллюстрация | [razer.com](https://www.razer.com/streaming-microphones/razer-seiren-v3-mini) |
| [HyperX SoloCast](models/hyperx-solocast.traypods) | Чёрный, Белый | Иллюстрация | [hyperx.com](https://hyperx.com/products/hyperx-solocast-usb-microphone) |
| [HyperX QuadCast](models/hyperx-quadcast.traypods) | Чёрный с красным | Выход на наушники | [hyperx.com](https://hyperx.com/products/hyperx-quadcast-usb-microphone) |
| [HyperX QuadCast S](models/hyperx-quadcast-s.traypods) | Чёрный, Белый | Выход на наушники | [hyperx.com](https://hyperx.com/products/hyperx-quadcast-s-usb-Microphone) |
| [HyperX DuoCast](models/hyperx-duocast.traypods) | Чёрный | Выход на наушники | [hyperx.com](https://hyperx.com/blogs/press/new-duocast-gaming-microphone-and-white-variations-for-quadcast-s-and-solocast) |
| [Elgato Wave 3](models/elgato-wave-3.traypods) | Чёрный, Белый | Выход на наушники | [elgato.com](https://www.elgato.com/us/en/p/wave-3-black) |
| [Rode NT-USB Mini](models/rode-nt-usb-mini.traypods) | Чёрный | Выход на наушники | [rode.com](https://rode.com/en-us/products/nt-usb-mini) |
| [FIFINE AM8](models/fifine-am8.traypods) | Чёрный, Белый, Розовый | Выход на наушники | [fifinemicrophone.com](https://fifinemicrophone.com/en-gb/collections/microphones-for-gaming/products/fifine-ampligame-am8-microphone) |
| [FIFINE AmpliGame A6V](models/fifine-ampligame-a6v.traypods) | Чёрный, Белый, Синий | Иллюстрация | [fifinemicrophone.com](https://fifinemicrophone.com/collections/microphones-for-streaming/products/fifine-ampligame-a6v-microphone) |
| [Maono DGM20](models/maono-dgm20.traypods) | Чёрный, Белый | Выход на наушники | [maono.com](https://www.maono.com/en-sp/blogs/news/dgm20-grb-usb-microphone-for-gamers-introduction) |
| [Shure SM7B](models/shure-sm7b.traypods) | Чёрный | Иллюстрация | [shure.com](https://www.shure.com/en-US/products/microphones/sm7b) |
| [Shure MV7+](models/shure-mv7-plus.traypods) | Чёрный, Белый | Выход на наушники | [shure.com](https://www.shure.com/en-US/docs/guide/MV7plus) |
| [Rode PodMic](models/rode-podmic.traypods) | Чёрный, Белый | Иллюстрация | [rode.com](https://rode.com/en-ca/products/podmic) |
| [Elgato Wave DX](models/elgato-wave-dx.traypods) | Чёрный | Иллюстрация | [elgato.com](https://www.elgato.com/us/en/p/wave-dx-dynamic-microphone) |
| [FIFINE K688](models/fifine-k688.traypods) | Чёрный, Белый, Розовый | Выход на наушники | [fifinemicrophone.com](https://fifinemicrophone.com/products/fifine-amplitank-k688-microphone) |
| [FIFINE K658](models/fifine-k658.traypods) | Чёрный | Выход на наушники | [fifinemicrophone.com](https://fifinemicrophone.com/collections/fifine-crowned-by-design/products/fifine-k658-microphone) |
| [Maono PD200X](models/maono-pd200x.traypods) | Чёрный, Белый | Выход на наушники | [maono.com](https://www.maono.com/products/maono-pd200x-dynamic-usb-and-xlr-internet-microphone) |
| [Shure SM58](models/shure-sm58.traypods) | Чёрный | Иллюстрация | [shure.com](https://www.shure.com/en-US/products/microphones/sm58) |
| [Rode NT1 Signature Series](models/rode-nt1-signature.traypods) | Чёрный, Красный, Розовый, Фиолетовый, Синий, Зелёный, Белый | Иллюстрация | [rode.com](https://rode.com/en-us/about/news-info/introducing-the-nt1-signature-series-studio-condenser-microphone) |
| [Audio-Technica AT2020](models/audio-technica-at2020.traypods) | Чёрный | Иллюстрация | [docs.audio-technica.com](https://docs.audio-technica.com/eu/at2020_english.pdf) |
| [Audio-Technica AT2020USB-X](models/audio-technica-at2020usb-x.traypods) | Чёрный | Выход на наушники | [docs.audio-technica.com](https://docs.audio-technica.com/all/AT2020USB-X_QSG_142317090_V3_11L_web_220726.pdf) |

## Как подбирали устройства

Это подборка распространённых устройств для разных сценариев. Для части техники открыты данные по продажам отдельных моделей, для части доступны только данные о брендах, обзоры и подборки. Порядок в таблице не отражает место по продажам.

- [Российский рынок наушников, М.Видео](https://www.mvideoeldorado.ru/ru/press-centr/press-relizy/detail?cHash=9c2d11a3f05001292d4a3105be2a140d&tx_news_pi1%5Bnews%5D=3625)
- [Продажи AliExpress в СНГ по моделям, I квартал 2026](https://itbestsellers.ru/statistics/detail.php?ID=59867)
- [Популярные умные колонки в России за 2025 год, М.Видео](https://mvideoeldorado.ru/ru/press-centr/press-relizy/detail/4177)
- [Продажи портативных колонок по брендам, Коммерсантъ](https://www.kommersant.ru/doc/8138122)
- [Спрос на портативные колонки по данным Яндекс Маркета, Прайм](https://1prime.ru/20250822/jandeks-861076554.html)
- [Гарнитуры профессиональных игроков, ProSettings](https://prosettings.net/guides/gaming-headset/)
- [Популярные студийные наушники у Thomann, Gearnews](https://www.gearnews.de/meistverkauften-studiokopfhoerer-2025-recording/)
- [Студийные мониторы, SAMESOUND](https://samesound.ru/gear/152426-luchshie-studijnye-monitory-na-lyuboj-byudzhet)
- [Сравнение микрофонов для записи и стриминга, Хабр](https://habr.com/ru/articles/1000226/)
- [Обзор USB-микрофонов, MusicRadar](https://www.musicradar.com/news/best-usb-microphones)
- [Микрофоны для стриминга, TechRadar](https://www.techradar.com/best/best-microphones-for-streaming)
- [Тесты полноразмерных наушников, RTINGS](https://www.rtings.com/headphones/reviews/best/by-type/over-ear-around)
- [Тесты беспроводных наушников, RTINGS](https://www.rtings.com/headphones/reviews/best/wireless-earbuds)

В таблицах даны ссылки на описания производителей, инструкции и обзоры. Рисунки TrayPods созданы из геометрических примитивов. Пропорции и оттенки стилизованы. Комплектации, расцветки и названия могут различаться по рынкам и ревизиям. Варианты одного устройства используют общую геометрию. Наличие рисунка не подтверждает проверку на физическом экземпляре или поддержку фирменных команд.

## Своя модель

Откройте [мастер](https://vovanbloger.github.io/traypods/#models), подготовьте один файл по [инструкции](https://github.com/VovanBloger/traypods/blob/main/MODELS.md) и проверьте поворот в светлой и тёмной темах. Если хотите поделиться результатом, отправьте только рисунок по [правилам проекта](https://github.com/VovanBloger/traypods/blob/main/CONTRIBUTING.md). Удалите строку `local` и любые личные сведения. Издатель проверяет рисунок и собирает общий индекс отдельно. Сетевые адреса, команды и сценарии в модель не добавляются.

[В начало](#устройства-traypods) · [Лицензия MIT](../../LICENSE) · [Обратно в библиотеку](../../README.md)
