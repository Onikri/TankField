## Tank Field • Alpha 7.1

[Скачать установщик](https://github.com/Onikri/TankField/releases/download/v0.1.0-alpha.7.1/TankField-Setup.exe) · [Portable EXE](https://github.com/Onikri/TankField/releases/download/v0.1.0-alpha.7.1/TankField.exe)

Спасибо всем, кто прислал примеры проблем с управлением и звуком. В этом обновлении я исправил несколько вещей, которые мешали тренироваться.

* **S и H** останавливают героя даже при зажатой правой кнопке мыши. Повторное назначение основной клавиши сохраняет запасную.
* **Пробел и Tab** больше не активируют случайные кнопки интерфейса при переключении таблицы. Короткое нажатие пробела возвращает камеру к герою.
* **Полный экран.** Чтобы вернуть игровой ракурс, нажмите на видеокамеру справа вверху или выберите «Вернуть игровую камеру» в меню Esc.
* **Звук.** Я убрал лишнее ожидание в 200 мс и перевёл вывод на WASAPI, чтобы уменьшить задержку и прерывания. Если звук по-прежнему дрожит, напишите, на каком устройстве и в какой момент это происходит.

Закройте клиент перед обновлением. Установщик сохраняет настройки. Если пользуетесь переносимой версией, замените TankField.exe.

### English

Thanks for reporting the input and audio problems. Stop and Hold now interrupt held right-click movement. Reassigning the primary key preserves your second binding. Switching the scoreboard with Tab and pressing Space no longer triggers stray button clicks. Tap Space to center on your hero. In full screen, use the video camera icon or the Esc menu to restore the game view.

Audio now uses shared-mode WASAPI with a WinMM fallback. I removed the extra 200 ms prebuffer to reduce delay and dropouts. If you still hear gaps, please include your audio device and the replay timestamp in your report.

Close the client before updating. Run the installer or replace the portable executable. Your settings are preserved.

Для Windows x64 с установленной Heroes of the Storm. Выберите **TankField-Setup.exe** для установки или **TankField.exe** для запуска без установки. В архиве **TankField-Community.zip** есть установщик и письмо сообществу. Сборка без цифровой подписи. Сетевые функции пока экспериментальные.

Windows x64 with Heroes of the Storm installed. Choose **TankField-Setup.exe** for installation or **TankField.exe** to run directly. The user interface is in Russian. These alpha binaries are unsigned. Online features are experimental.

[Русская инструкция](https://github.com/Onikri/TankField/blob/main/docs/RU.md) · [English guide](https://github.com/Onikri/TankField/blob/main/docs/EN.md) · [Feedback](https://github.com/Onikri/TankField/issues/new)

[Трейлер RU](https://github.com/Onikri/TankField/releases/download/v0.1.0-alpha.1/TankField-ru.mp4) · [Trailer EN](https://github.com/Onikri/TankField/releases/download/v0.1.0-alpha.1/TankField-en.mp4) · 1080p60 · 2:36

Music: [Five Armies](https://incompetech.com/music/royalty-free/index.html?isrc=USUAN1100875) by Kevin MacLeod, [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). Mixed with transition effects and synchronized to video.
