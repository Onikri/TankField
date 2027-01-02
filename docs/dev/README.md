# Tank Field для разработчиков

Руководство по коду [Alpha 8](https://github.com/Onikri/TankField/tree/v0.1.0-alpha.8). Ссылки открывают файлы в текущей ветке. Если номера строк изменились, ищите указанное имя функции.

[Сборка, тесты и диагностика](testing.md) · [Клиент, движок и реплеи](runtime.md) · [Сценарии, карты и сеть](features.md) · [Руководство игрока](../RU.md)

[Справочник по файлам и функциям](index/README.md) · [Как изменить расчёт объектов](objectives.md)

## Alpha 8. Редактор сценариев

| Что менять | Где |
|---|---|
| Шаги создания и восемь целей обучения | [steps.rs](../../native/hots-native-app/src/engine_lessons/steps.rs) |
| Чего не хватает сценарию и куда ведёт щелчок | [checks.rs](../../native/hots-native-app/src/engine_lessons/checks.rs) |
| Пояснения к настройкам | [hints.rs](../../native/hots-native-app/src/engine_lessons/hints.rs), новый вид узла без пояснения не соберётся |
| Страница-инструкция и «Пройти пример» | [guide.rs](../../native/hots-native-app/src/engine_lessons/guide.rs) |
| Поля узлов | [fields.rs](../../native/hots-native-app/src/engine_lessons/fields.rs), тест `nothing_is_wider_than_its_column` ловит поля за краем колонки |
| Формат файла и совместимость с Alpha 7.1 | [scenario.rs](../../native/hots-native-app/src/engine_lessons/scenario.rs), список `SINCE_2` |
| Вомбо-комбо | [wombo.rs](../../native/hots-native-app/src/engine_lessons/wombo.rs) и таблица [wombo.txt](../../native/hots-native-app/src/engine_lessons/wombo.txt) |
| Случайные места и герои | [chance.rs](../../native/hots-native-app/src/engine_lessons/chance.rs) |

Точка отмотки в [rewind.rs](../../engine/hots-engine/src/play/rewind.rs) пишется с часами картинки на границе такта (`at_the_boundary`). Без этого короткая отмотка назад могла уронить движок.

## Авторство и поставка

В [main.rs](../../native/hots-native-app/src/main.rs) хранится таймер текущего запуска. В [ui.rs](../../native/hots-native-app/src/ui.rs) функция `launch_credit` рисует сведения из [приложения B](../../NOTICE) поверх интерфейса в течение шести секунд. Функция `project_license` открывает полные тексты лицензий в настройках. Обе лицензии встроены в EXE через `include_str!`.

[Установщик](../../tools/community/setup.nsi) показывает авторство на приветственном экране, затем открывает текст CPAL и устанавливает обе лицензии рядом с программой. При выпуске новой версии сверяйте ссылки на тег в клиенте, мастере установки, NOTICE и руководстве. [Проверка поставки](testing.md#alpha-72).

## Alpha 7.1. Управление и звук

[Путь события от клавиатуры до приказа](runtime.md#обработка-клавиш) · [Поток вывода звука](runtime.md#вывод-звука) · [Регрессионная проверка](testing.md#проверка-alpha-71)

## Alpha 7. Как попадание попадает в F9 и в тренировку

```mermaid
flowchart TD
    Hit["Событие урона или лечения"] --> Hooks["mod.rs · регистрация обработчиков"]
    Hooks --> Combat["combat.rs · попадание, источник, цель"]
    Hooks --> Tactics["tactics.rs · сигнал о попадании"]
    Tactics --> Drill["drill.rs · условия упражнения"]
    Drill --> Training["trainings.rs · результат тренировки"]
    Combat --> Meter["meter.rs · группа и фильтр целей"]
    Why["why.rs · поправки к урону"] --> Combat
    Meter --> Details["reasons.rs · разбивка по целям"]
    Names["game_ui_catalog.rs и upon.tsv"] --> Details
```

В [mod.rs](../../engine/hots-engine/src/play/mod.rs) оба обработчика должны получить один и тот же удар. Если счётчик видит урон, а упражнение не засчитывает попадание, проверьте передачу сигнала из combat::takes в tactics::hears. Повторите один выстрел с закрытым и с открытым F9.

В [why.rs](../../engine/hots-engine/src/play/why.rs) усиление исходящего урона относится к атакующему. Броня и поглощение проверяются отдельно для каждой цели. В [reasons.rs](../../native/hots-native-app/src/ar/meter/reasons.rs) сравните подписи на двух целях с разной бронёй. Для проверки локализации откройте [каталог](../../native/hots-native-app/src/game_ui_catalog.rs) и [таблицу названий](../../native/hots-native-app/src/upon.tsv).

## Проверка громкости

```mermaid
flowchart LR
    UI["Настройки звука"] --> Mix["sound.rs · микшер"]
    Channel["Громкость категории"] --> Mix
    Master["Общая громкость"] --> Mix
    Mix --> PCM["Stream::publish · стерео PCM"]
    PCM --> Feed["piece · поток вывода"]
    Feed --> WASAPI["WASAPI · событие устройства"]
    Feed --> Fallback["WinMM · резервный вывод"]
    Feed --> WAV["PLAY_SOUND_FILE · запись для теста"]
```

Воспроизведите один отрезок матча с одинаковыми настройками камеры. По очереди поставьте на ноль музыку и эффекты. В каждом случае должна замолчать только выбранная категория. Затем верните обе и установите общую громкость на ноль. Проверяйте сигнал на выходе [микшера](../../engine/hots-engine/src/play/sound.rs).

## С чего начать

| Задача | Первый файл | Где проверить результат |
|---|---|---|
| Изменить палитру | [theme.rs](../../native/hots-native-app/src/theme.rs), `Theme::palette` | Переключить все три темы и перезапустить клиент |
| Добавить действие в меню | [ui.rs](../../native/hots-native-app/src/ui.rs), `PaletteAction` | Меню, поиск команд, горячая клавиша |
| Изменить управление камерой | [engine_camera.rs](../../native/hots-native-app/src/engine_camera.rs) | Пауза, движение, возврат к игровой камере |
| Разобраться с открытием реплея | [engine_view.rs](../../native/hots-native-app/src/engine_view.rs), `Engine::open` | События `Opening` и `Ready`, затем перемотка |
| Изменить отчёт | [report.rs](../../native/replay-analytics/src/report.rs) | [Экран анализа](../../native/hots-native-app/src/analysis/mod.rs) |
| Добавить цель тренировки | [scenario.rs](../../native/hots-native-app/src/engine_lessons/scenario.rs), `Goal` | Чтение старого файла, запуск, успех и провал |
| Изменить рельеф | [sculpt.rs](../../native/hots-map-project/src/sculpt.rs) | Отмена, повтор, сохранение, тестовый матч |
| Изменить сетевое сообщение | [wire.rs](../../native/hots-room/src/wire.rs) | Два клиента одной сборки, включая поздний вход |

## Границы проекта

```mermaid
flowchart TD
    UI["tank-field-native · egui"] --> View["Engine · engine_view.rs"]
    View -->|Command| Play["hots_play · live.rs"]
    Play -->|Event| View
    Play -->|Picture| GPU["surface · D3D11 / D3D12"]
    GPU --> UI
    UI --> Editor["map_editor"]
    Editor --> Project["hots-map-project"]
    Editor -->|sync| View
    UI --> Analysis["replay-analytics"]
    UI --> Rooms["hots-room"]
    UI --> Data["hots-game-data"]
```

Схема показывает связи во время работы. Фактический граф зависимостей Cargo можно получить из корня проекта без запуска игры.

```powershell
cargo metadata --locked --format-version 1 --no-deps |
  ConvertFrom-Json | Select-Object -ExpandProperty packages |
  Sort-Object name | Format-Table name, manifest_path
```

В [корневом workspace](../../Cargo.toml) находятся клиент и прикладные библиотеки. У [hots-engine](../../engine/hots-engine/Cargo.toml) собственный workspace. При сборке Windows-клиента [shards.py](../../decomp/scripts/port/shards.py) создаёт ещё один граф крейтов, делит сгенерированный Rust на части и собирает `libhots_play.rlib`. [Скрипт клиента](../handover/client_standalone.cmd) передаёт эту библиотеку через `--extern`. Поэтому `cargo tree` корневого проекта не показывает весь путь выполнения матча.

## Где искать данные

| Каталог | Обязанность |
|---|---|
| [hots-game-data](../../native/hots-game-data) | Поиск установки игры, доступ к хранилищу CASC и линковка CascLib |
| [hots-formats](../../native/hots-formats) и [hots-import](../../native/hots-import) | Разбор форматов и подготовка данных для потребителей |
| [hots-replay-card](../../native/hots-replay-card) | Краткая информация об участниках реплея |
| [hots-replay-core](../../engine/hots-replay-core/src/lib.rs) | Модули модели симуляции. Блок `legacy` за `cfg(any())` исключён из компиляции |
| [hots-loader](../../native/hots-loader) | Загрузка, обработка тактов и представление данных HSIM |
| [hots-engine/src/play](../../engine/hots-engine/src/play) | Исполнение матча, камера, ввод, перемотка и вывод кадра |
| [hots-map-catalog](../../native/hots-map-catalog) | Каталог карт и их представление |
| [hots-map-project](../../native/hots-map-project) | Сохраняемая модель авторской карты, история и проверка |
| [replay-analytics](../../native/replay-analytics/src) | Метрики, отчёты и оценки боёв |

## Перед отправкой изменений

1. Укажите версию клиента, сборку HotS и режим запуска. Для реплея добавьте номер такта или время события.
2. Опишите наблюдаемое поведение до и после изменения. Для графики приложите снимки одного ракурса и такта.
3. Укажите выполненные проверки. Отдельно отметьте, запускали ли вы клиент с движком, стандартные тесты Rust или сетевую сессию.
4. Просмотрите `git diff --cached --stat`. Не прикладывайте к публичному обсуждению ключи, приглашения в комнаты, дампы, персональные данные или чужие реплеи без разрешения.
