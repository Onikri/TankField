# Tank Field

[**Все возможности**](docs/FEATURES.md) · [Русский](docs/RU.md) · [English](docs/EN.md) · [Build notes](docs/BUILD.md) · [Для разработчиков](docs/dev/README.md)

[**Установить для Windows x64**](https://github.com/Onikri/TankField/releases/download/v0.1.0-alpha.4/TankField-Setup.exe) · [**Portable EXE**](https://github.com/Onikri/TankField/releases/download/v0.1.0-alpha.4/TankField.exe) · [Все файлы / All downloads](https://github.com/Onikri/TankField/releases/latest)

Tank Field помогает разбирать матчи Heroes of the Storm, отрабатывать игровые ситуации и создавать собственные сценарии и карты. Для запуска нужна установленная игра.

Tank Field is a fan project for reviewing Heroes of the Storm replays, practicing team fights and building custom scenarios and maps. Requires a local installation of Heroes of the Storm.

[Трейлер на русском](https://github.com/Onikri/TankField/releases/download/v0.1.0-alpha.1/TankField-ru.mp4) · [English trailer](https://github.com/Onikri/TankField/releases/download/v0.1.0-alpha.1/TankField-en.mp4)

![Tank Field](docs/Eclipse.png)

## Боевой счётчик и манекены

Нажмите **F9** в матче, проведите комбинацию и снова нажмите **F9**. В окне останутся урон, лечение и поглощение за выбранный отрезок. В песочнице раскройте **Манекены**, выберите сторону и щёлкните на карте. [Как сравнить попытки и проверить лечение](docs/FEATURES.md#боевой-счётчик)

## Что можно делать в Tank Field

* **Разбирать матчи.** Перемотайте реплей к нужному бою, смените камеру и проверьте, где команда потеряла опыт или позицию. Возьмите управление героем прямо из записи.
* **Объяснять решения.** Покажите стрелкой путь отхода, измерьте расстояние и привяжите метку к герою. Сравните до пяти вариантов одного эпизода.
* **Тренироваться.** Выберите одно из 23 упражнений или перенесите бой в лабораторию. Измените таланты, здоровье и откаты, затем запустите серию боёв.
* **Собирать сценарии.** Задайте цель, расставьте участников, настройте маршруты, события и реакции противников.
* **Работать с командой.** Соберите базу реплеев, распределите роли, следите за показателями игроков. Комнаты и приглашения пока экспериментальные.
* **Создавать карты.** Измените рельеф, проведите линии, поставьте лагеря и добавьте собственные правила. Проверить карту можно прямо из редактора.

[Подробное описание всех режимов, инструментов и ограничений](docs/FEATURES.md)

### Установка Alpha 4

Закройте старый клиент. При первой установке выберите папку, ярлыки, локальную инструкцию и тему. Обновление сохраняет папку и настройки. Для переноса сначала удалите прежнюю установку через параметры Windows. Пользовательские данные останутся в профиле.

Если на поле не появляются рисунки, нажмите **2D** внизу панели рисования. При ошибке шейдера резервный режим включается автоматически.

## Разработчикам / Developer guide

[Карта кодовой базы](docs/dev/README.md) связывает типовые задачи с файлами и точками входа.

* [Клиент и движок](docs/dev/runtime.md) · запуск, поток команд, открытие реплея, смена камеры и темы.
* [Игровые инструменты](docs/dev/features.md) · сценарии, история карты, аналитика, комнаты и команды.
* [Тесты и диагностика](docs/dev/testing.md) · режимы сборки, автоматизация, журналы и разбор ошибок.

## Как отправить отчёт об ошибке

1. Повторите проблему. Если клиент закрылся, запустите его ещё раз.
2. Откройте настройки сочетанием **Ctrl+,** и нажмите **Сохранить отчёт об ошибках** в блоке «Диагностика» слева.
3. В Проводнике выберите **TankField-report.txt** и отправьте его разработчику вместе с описанием того, что произошло.

Если программа вообще не открывается, нажмите Win+R и введите `%LOCALAPPDATA%\TankField`. Пришлите `TankField-errors.log` и, если есть, `TankField-errors-before.log`. [Что входит в отчёт](docs/RU.md#диагностика).

## Альфа-тест / Alpha feedback

[Сообщить об ошибке / Report an issue](https://github.com/Onikri/TankField/issues/new). Укажите версию игры, карту и шаги для повторения. Please include the game build, battleground and reproduction steps. Avoid posting private information.

Unofficial community project. Not affiliated with Blizzard Entertainment. Game assets are not included in the source distribution.
