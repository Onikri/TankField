[К оглавлению](README.md) · [Инструкция сборки Windows](../BUILD.md)

# Сборка, тесты и диагностика

Команды ниже выполняются в PowerShell из корня репозитория. Начните с самого узкого теста, который воспроизводит проблему.

## Работа без запуска игры

Для тестов модели карты не нужны запущенный клиент, скачанный EXE или локальная карта. Потребуются Rust, системный линкер и доступ к зависимостям Cargo либо заполненный кэш.

```powershell
cargo metadata --locked --format-version 1 --no-deps | Out-Null
cargo test --locked -p hots-map-project --lib
cargo test --locked -p hots-map-project --lib history::tests::many_wide_strokes_do_not_fill_the_memory_or_the_file -- --exact
```

В Alpha 1 полный набор этой библиотеки содержит 13 тестов. Он охватывает историю правок, стыки, утёсы, спуски, сцены и поселения. Тесты не проверяют графический вывод и сетевую синхронизацию. Для повторения в подготовленном окружении добавьте `--offline` после `cargo test`.

## Что именно собирается

| Режим | Что меняется |
|---|---|
| Без `engine` | У клиента есть [заглушка](../../native/hots-native-app/src/engine_absent.rs). Такой запуск не подтверждает работоспособность симуляции |
| `engine` | Подключаются движок и дополнительные зависимости клиента, включая аналитику, комнаты и редактор |
| `standalone` | Включает `engine` и режим поставки данных игры, ресурс движка встраивается в EXE |

Точное раскрытие флагов находится в [Cargo.toml клиента](../../native/hots-native-app/Cargo.toml). Для полной сборки следуйте [BUILD.md](../BUILD.md). У этой альфы есть зависимость от **готового TankField.exe версии Alpha 1**. [prepare.py](../../tools/community/prepare.py) проверяет SHA256 и извлекает встроенные таблицы в `.codex-local/standalone/image.pack`. Установщик и EXE другой версии не подходят. При переходе на другую базовую версию заново проверьте формат и источник ресурса.

[client_standalone.cmd](../handover/client_standalone.cmd) настраивает MSVC, проверяет CascLib, запускает сборку движка и передаёт переменные в Cargo. `TANK_FIELD_ENGINE` указывает каталог с `libhots_play.rlib`. `TANK_FIELD_IMAGE` используется в [places.rs](../../native/hots-native-app/src/places.rs) при компиляции. `TANK_FIELD_KEEP_ENGINE` пропускает сборку библиотеки, если переменная определена. При первом запуске или после изменения движка оставьте её неопределённой.

[build.cmd](../../tools/community/build.cmd) дополнительно вызывает [NSIS](../../tools/community/setup.nsi). Если изменился только установщик и EXE уже лежит в `portable-dist/Community`, вызовите `makensis tools/community/setup.nsi` из корня. Проверьте установку, ярлык, запуск и удаление в тестовой учётной записи Windows.

## Автоматическая проверка клиента

[automation.rs](../../native/hots-native-app/src/automation.rs) читает команды из каталога `inbox` в порядке имён файлов. Используйте личный временный каталог. Любой, кто может писать туда, может отправлять команды запущенному приложению. Не подключайте к нему общую сетевую папку.

Пример для PowerShell 7 и Windows x64 запускает отдельный процесс с собственным каталогом настроек. Укажите путь к собранному клиенту. Нужна установленная игра. Переменные окружения задаются только для дочернего процесса.

```powershell
$exe = (Resolve-Path '.\.codex-local\standalone\TankField.exe').Path
$run = Join-Path $env:TEMP ("TankField-" + [guid]::NewGuid())
$inbox = Join-Path $run 'inbox'
New-Item -ItemType Directory -Force $inbox | Out-Null
$batch = @(
    'input alone on'
    'wait 1'
    'engine_show'
    'engine start tank-field'
    'wait_loaded 160'
    'wait 2'
    'screenshot arena'
    'engine_state state'
)
$batch | Set-Content -Encoding utf8 (Join-Path $inbox '01.tmp')
Rename-Item -LiteralPath (Join-Path $inbox '01.tmp') -NewName '01.txt'
$start = [System.Diagnostics.ProcessStartInfo]::new($exe)
$start.UseShellExecute = $false
$start.Environment['TANK_FIELD_AUTOMATION'] = $run
$start.Environment['TANK_FIELD_AUTOMATION_ONCE'] = '1'
$start.Environment['TANK_FIELD_DATA_DIR'] = Join-Path $run 'profile'
$proc = [System.Diagnostics.Process]::Start($start)
Write-Output $run
if (-not $proc.WaitForExit(210000)) { throw "Timeout, inspect $run" }
Get-Content "$run/out/01.log"
if ((Get-Content "$run/out/01.done" -Raw -ErrorAction Stop).Trim() -ne 'ok') {
    throw "Failed, inspect $run/out/01.log"
}
$state = Get-Content "$run/out/state.json" -Raw -ErrorAction Stop | ConvertFrom-Json
$state | Select-Object stage, position, error
if ($state.stage -ne 'Running') { throw "Unexpected stage $($state.stage)" }
Get-Item "$run/out/arena.png" -ErrorAction Stop
```

Файл `01.done` записывается последним. Сначала проверяйте его содержимое и `01.log`, затем `state.json` и изображение. Состояние `Running` не гарантирует, что на снимке видна карта. После тайм-аута процесс может остаться открытым. Проверьте окно и журнал, прежде чем повторять запуск.

Для серийных проверок уберите `TANK_FIELD_AUTOMATION_ONCE`. Отправляйте следующий пакет после завершения предыдущего. Сначала запишите файл с расширением `.tmp` и переименуйте его в `.txt`. В конце отправьте `quit`. Символ `#` начинает комментарий даже внутри строки команды.

## Диагностика

| Наблюдение | Следующий шаг |
|---|---|
| Не найден `CascLibRUS.lib` | Проверьте конфигурацию ReleaseUS для статического CRT и [поиск библиотеки](../../native/hots-game-data/build.rs). При ручном пути `CASCLIB_LIB_DIR` указывает папку с библиотекой |
| Ошибка `--extern hots_play` | Проверьте результат сборки shards и совпадение `PLAY_TARGET` с каталогом библиотеки. Уберите `TANK_FIELD_KEEP_ENGINE` и пересоберите |
| Не видна игра после изменения пути | В `places::game` результат поиска кэшируется через `OnceLock`. Перезапустите процесс |
| Матч не переходит в `Running` | Смотрите [стадии запуска](runtime.md), наличие карты в кэше и ошибку в `engine_state` |
| Изменение пропало после повторного открытия карты | Сравните состояние `Project`, сериализацию и синхронизацию с движком по [схеме редактора](features.md) |

Для standalone каталог пользовательских данных обычно находится в `%LOCALAPPDATA%\TankField`. `TANK_FIELD_DATA_DIR` имеет приоритет в `places::kept`. Проверьте `tank-field-native-runtime.log`, `tank-field-journal.log` и журнал предыдущего запуска `tank-field-journal-before.log`. Выбор пути описан в [main.rs](../../native/hots-native-app/src/main.rs#L135). Перед публикацией фрагмента удалите пути профиля, имена игроков и данные приглашений.

## Проверка рисунков в Alpha 2

В [ar/mod.rs](../../native/hots-native-app/src/ar/mod.rs) клиент получает матрицу камеры из кадра движка, переводит координаты мыши в координаты карты и формирует слой фигур. Если матрицы нет, направление луча рассчитывается из позы показанной камеры. До загрузки высот используется плоскость на высоте цели камеры. На перепадах рельефа эта оценка может быть неточной.

В обычном режиме движок рисует фигуры через Direct3D. При отсутствии матрицы, ошибке слоя или ручном выборе **2D** клиент выводит линии и подписи через [flat.rs](../../native/hots-native-app/src/ar/flat.rs). В этом режиме нет отсечения по глубине сцены, а объёмные эффекты и заливка упрощены.

1. В отдельном тестовом профиле откройте арену. Включите рисование, выберите стрелку и протяните мышь по карте. Добавьте круг, затем сдвиньте камеру. Обе фигуры должны остаться в тех же местах карты.
2. Сохраните `engine_state`. Посмотрите `lessons.marks.marks` (ввод), `ar.ground` (высоты), `ar.error` (ошибка отрисовки) и `ar.flat` (фактический режим). В 2D значение `ar.shapes` может быть нулевым, поскольку оно считает фигуры, переданные движку.
3. Для проверки автоматического перехода запустите отдельный процесс с переменной `PLAY_AR_SHADER`, содержащей абсолютный путь к тестовому файлу с единственной строкой `#error simulated failure`. Повторите рисунок. Ожидается ошибка компиляции в `ar.error`, значение `ar.flat = true` и видимые фигуры. Завершите процесс и повторите без переменной.
4. Если фигуры попали в состояние, но изображение пустое и ошибки нет, сравните скриншоты до и после нажатия **2D**. Приложите модель видеокарты, версию драйвера, масштаб экрана и разрешение.

## Экспорт диагностики в Alpha 3

[diagnostics.rs](../../native/hots-native-app/src/diagnostics.rs) записывает отдельные технические события. Функция `failure` извлекает имя исходного файла, строку, категорию и возможный шестнадцатеричный код. Исходное сообщение остаётся в локальном журнале. В `event` передавайте только заранее определённые технические поля. Не передавайте содержимое реплеев, имена пользователей, пути и сообщения сервера.

Команда автоматизации `support_report` вызывает тот же экспорт, что и кнопка в настройках, без открытия Проводника. Проверьте два последовательных запуска на отдельном профиле. Во втором воспроизведите ошибку шейдера из предыдущего раздела. В отчёте должны быть записи `drawing click`, `drawing committed`, `Direct3D drawing` и переход на `2d=true`. При проверке конфиденциальности добавьте уникальную контрольную строку командой `log` и убедитесь, что она осталась только в локальном журнале.
