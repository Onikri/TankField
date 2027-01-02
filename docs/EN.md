# Tank Field • Alpha guide

[Windows x64 downloads](https://github.com/Onikri/TankField/releases/tag/v0.1.0-alpha.8) · [Русский](RU.md)

Upgrades reuse the existing folder. Uninstall the previous copy first to relocate it. Your profile is preserved. If annotations disappear, click **2D** at the bottom of the drawing toolbar.

## Controls and camera

Take control of a hero in the sandbox. In the regular game view, **S** stops movement and **H** holds position. Both interrupt a held right-click move. Release and press the mouse button again to resume. **Tab** toggles the scoreboard. Tap **Space** to center the camera. Hold it to follow the hero if that option is enabled.

Press **F11** for full screen. Click the video camera at the top right or choose **Esc → Вернуть игровую камеру** to restore the game view. This is useful in first-person and third-person modes, where S moves backward and Space jumps.

To rebind a key, open **Esc → Управление: клавиши и наборы** in full screen. Select a profile and click either binding slot, then press the key. Right-click a slot to clear it. Esc cancels capture. Reusing a key can remove it from another action in the same control mode. Assigning the same primary key again preserves the secondary binding.

## Audio

Open **Esc → Громкость**. Check both the master volume and the effects slider if spells are silent. The client uses Windows shared-mode WASAPI and falls back to WinMM if it cannot open WASAPI. If audio breaks up, include the output device, connection type, map and replay timestamp with your [error report](#error-report).

## Combat meter

Press **F9** to start a sample and press it again to stop. All ten heroes are counted, the window shows the ones you choose. Shift + left click a hero on the map, or use the plus button in the window, to add or remove him. Damage, healing and damage taken are split by hero, ability and target. In the sandbox expand **Манекены** to place enemy or allied dummies. Right-click to finish placement. HP and armor sliders are estimates only. The 20% button lowers actual allied dummy health for healing practice.

## Error report

Press **Ctrl+,** and click **Сохранить отчёт об ошибках** on the left. Send `TankField-report.txt` manually. After a crash, reopen the client once and save the report immediately. If startup fails, look for `TankField-errors.log` and `TankField-errors-before.log` in `%LOCALAPPDATA%\TankField`.

## First launch

1. Install Heroes of the Storm through Battle.net. Tank Field reads your local game assets. No source checkout is required.
2. Choose **TankField-Setup.exe** for a per-user installation with a choice of folder, shortcuts, local guide and initial theme, or **TankField.exe** for a standalone launch. **TankField-Community.zip** contains the installer, welcome letters and a quick start note.
3. If a battleground is missing from the Battle.net cache, open it in the game once. Older replays may need an internet connection.
4. The interface is in Russian. Press Ctrl+, for settings and themes, Ctrl+K to search commands and F1 for shortcuts.

## Try it out

* **Реплеи (Replays).** Open a .StormReplay file, find a fight on the timeline and pause. Switch camera views. Select a hero and choose «Отыграть с этого места» to try another play, then return to the recording.
* **Анализ (Analysis).** Compare players and inspect estimated win probability and missed XP. Simulation results are estimates.
* **Practice.** Pick a drill or set up heroes, levels and talents in the sandbox. Open «Сценарии» to define objectives and enemy behavior for a repeatable drill.
* **Команда (Team).** Manage replays, player roles and stats. Use the same build for everyone in a room. Online features depend on server availability and were not verified over the internet for this alpha.
* **Редактор карт (Map editor).** Shape terrain, place buildings and mercenary camps, then press «Играть» to playtest. Ice Crown in the trailer is a separate map pack.

## Scenarios

Open “Сценарии” (Scenarios) → “Создать сценарий” (Create).

* **Собрать по шагам (step by step).** Choose the skill, heroes, enemy behavior, goal and rules.
* **Пройти пример (guided example).** Six tasks inside the editor, from opening the plan to saving the drill.
* **Tabs.** Heroes, Plan, Rules, More. The line above the buttons names what is missing. Click it to go there.
* **Share.** In “Мои сценарии” choose “…” → “Показать файл” and send that file. The other player adds it with “Добавить файл”.

Scenarios that use the new Alpha 8 features do not open in Alpha 7.1.

## Known limitations and feedback

These experimental binaries are unsigned. Compare the output of `Get-FileHash .\TankField.exe` in PowerShell with SHA256.txt from the release. Settings, maps and cache remain under `%LOCALAPPDATA%\TankField` after uninstalling through Windows Settings. Back up your maps and scenarios before updating.

[Report an issue](https://github.com/Onikri/TankField/issues/new) with your client and game builds, battleground, steps and replay timestamp. Remove personal data before posting screenshots or logs publicly.

## Objective efficiency

Re-analyze older matches. The team comparison covers 15 maps. It divides total structure damage by activations, including zero-damage uses. A dash means no uses. Towers of Doom uses estimated altar shots. Braxis counts waves for both sides. Hanamura groups registered building hits by payload.

## Credits and license

“Tank Field by Onikri” appears for six seconds at startup. Open Settings (Настройки) → About and license (О программе и лицензия) to read [CPAL 1.0](../LICENSE), the CascLib license and access the source link. Setup also places both texts next to TankField.exe.
