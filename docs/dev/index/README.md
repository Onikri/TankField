# Справочник по исходникам Alpha 5

[Руководство разработчика](../README.md) · [Пример изменения аналитики](../objectives.md)

В каждом разделе найдите имя файла через Ctrl+F. Номер строки открывает реализацию. Сигнатуры показывают аргументы и результат. Комментарии приведены на языке исходника. Список вызовов извлечён из текста тела и служит подсказкой для поиска. Он может включать конструкторы и не разрешает динамические вызовы.

В разделах auto и raw процедуры сгруппированы по файлам. Адрес соответствует имени f_ в шестнадцатеричной записи. После знака × указано число аргументов. Назначение безымянных процедур по одному адресу определить нельзя.

Включены отслеживаемые файлы проекта, кроме страниц этого справочника. Для Rust перечислены явные определения функций и методов. Макросы, замыкания и сгенерированные при компиляции методы отдельно не разворачиваются.

## auto · Портированные процедуры по адресам

368 файлов

- [a0024.rs … a00bc.rs](auto-01.md)

- [a00bd.rs … a01b6.rs](auto-02.md)

- [a01b7.rs … a025a.rs](auto-03.md)

## engine-assets · Ресурсы движка

2 файлов

- [Cargo.toml … lib.rs](engine-assets-01.md)

## hots-engine · Симуляция матча и синхронизация

102 файлов

- [Cargo.lock … surface.rs](hots-engine-01.md)

- [system.rs … rt.rs](hots-engine-02.md)

## hots-formats · Чтение и запись форматов игры

140 файлов

- [Cargo.toml … context_life.rs](hots-formats-01.md)

- [cooldown_list.rs … region.rs](hots-formats-02.md)

- [replay_effects.rs … xray_inputs.rs](hots-formats-03.md)

## hots-game-data · Каталог игровых объектов и зависимостей

30 файлов

- [Cargo.toml … lib.rs](hots-game-data-01.md)

## hots-import · Импорт игровых данных

18 файлов

- [Cargo.toml … shader_cache.rs](hots-import-01.md)

## hots-loader · Загрузка игровых ресурсов

20 файлов

- [Cargo.toml … lib.rs](hots-loader-01.md)

## hots-map-catalog · Поиск и описание карт

24 файлов

- [Cargo.toml … words.txt](hots-map-catalog-01.md)

## hots-map-project · Проект карты и редактор

50 файлов

- [Cargo.toml … swatch.rs](hots-map-project-01.md)

## hots-native-app · Окна клиента, управление, сцена и разбор матчей

185 файлов

- [Cargo.toml … facts.rs](hots-native-app-01.md)

- [fields.rs … marks.rs](hots-native-app-02.md)

- [mod.rs … scene_model.wgsl](hots-native-app-03.md)

- [shadow.wgsl … water.wgsl](hots-native-app-04.md)

## hots-render · Отрисовка сцены

3 файлов

- [Cargo.toml … m3.rs](hots-render-01.md)

## hots-replay-card · Метаданные реплеев для списка матчей

4 файлов

- [Cargo.toml … real_replays.rs](hots-replay-card-01.md)

## hots-replay-core · Симуляция и обработка реплеев

101 файлов

- [Cargo.lock … fog.rs](hots-replay-core-01.md)

- [galaxy_compile.rs … offset_point.rs](hots-replay-core-02.md)

- [pathing.rs … sim_host_stream.rs](hots-replay-core-03.md)

- [sim_leaves_generated.rs … sim_leaves_generated.rs](hots-replay-core-04.md)

- [sync_checksum.rs … weapon_fire.rs](hots-replay-core-05.md)

- [weapon_tick.rs … trigger_98785_snapshot07.txt](hots-replay-core-06.md)

## hots-room · Комнаты, подключения и обмен данными

16 файлов

- [Cargo.toml … teams.rs](hots-room-01.md)

## hots-runtime · Состояние исполнения

2 файлов

- [Cargo.toml … lib.rs](hots-runtime-01.md)

## project · Сборка, упаковка, документы и настройки

27 файлов

- [.gitattributes … wizard.bmp](project-01.md)

## raw · Низкоуровневые процедуры движка

596 файлов

- [r000a.rs … r001c.rs](raw-01.md)

- [r001d.rs … r0023.rs](raw-02.md)

- [r0024.rs … r0033.rs](raw-03.md)

- [r0034.rs … r003d.rs](raw-04.md)

- [r003e.rs … r0046.rs](raw-05.md)

- [r0047.rs … r0053.rs](raw-06.md)

- [r0054.rs … r005f.rs](raw-07.md)

- [r0060.rs … r006e.rs](raw-08.md)

- [r006f.rs … r007f.rs](raw-09.md)

- [r0080.rs … r008c.rs](raw-10.md)

- [r008d.rs … r0099.rs](raw-11.md)

- [r009a.rs … r00b3.rs](raw-12.md)

- [r00b4.rs … r00ce.rs](raw-13.md)

- [r00cf.rs … r00d9.rs](raw-14.md)

- [r00da.rs … r00e5.rs](raw-15.md)

- [r00e6.rs … r00f1.rs](raw-16.md)

- [r00f2.rs … r00fd.rs](raw-17.md)

- [r00fe.rs … r0109.rs](raw-18.md)

- [r010a.rs … r011b.rs](raw-19.md)

- [r011c.rs … r0135.rs](raw-20.md)

- [r0136.rs … r0149.rs](raw-21.md)

- [r014a.rs … r0157.rs](raw-22.md)

- [r0158.rs … r0166.rs](raw-23.md)

- [r0167.rs … r0181.rs](raw-24.md)

- [r0182.rs … r0198.rs](raw-25.md)

- [r0199.rs … r01b2.rs](raw-26.md)

- [r01b3.rs … r01b9.rs](raw-27.md)

- [r01ba.rs … r01c7.rs](raw-28.md)

- [r01c8.rs … r01d9.rs](raw-29.md)

- [r01da.rs … r01e6.rs](raw-30.md)

- [r01e7.rs … r01e8.rs](raw-31.md)

- [r01e9.rs … r01ee.rs](raw-32.md)

- [r01ef.rs … r0200.rs](raw-33.md)

- [r0201.rs … r0215.rs](raw-34.md)

- [r0216.rs … r0228.rs](raw-35.md)

- [r0229.rs … r0239.rs](raw-36.md)

- [r023a.rs … r023e.rs](raw-37.md)

- [r023f.rs … r0243.rs](raw-38.md)

- [r0244.rs … r0253.rs](raw-39.md)

- [r0254.rs … r025d.rs](raw-40.md)

- [r025e.rs … r0260.rs](raw-41.md)

- [r0261.rs … r0262.rs](raw-42.md)

## replay-analytics · События реплея, расчёты метрик и отчёты

34 файлов

- [Cargo.toml … telemetry.rs](replay-analytics-01.md)
