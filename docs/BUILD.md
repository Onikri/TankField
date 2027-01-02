# Windows x64 build notes

**Для запуска** достаточно готового EXE и установленной игры. Для сборки исходников альфы нужны также данные движка из этого EXE. Полная сборка в чистом окружении пока не проверена.

[Developer guide in Russian](dev/README.md) · [Tests and diagnostics](dev/testing.md)

## Windows audio in Alpha 7.1

The Windows client uses the existing `windows` crate with the `Win32_Media_Audio`, `Win32_System_Com` and `Win32_System_Threading` features. No extra audio runtime is bundled. Rebuild the engine library before linking the client because the two now share the `sound::set_output` callback. See the [device test](dev/testing.md#диагностика-звука-на-windows).

## Requirements

Use a short checkout path on Windows, Rust stable x64 MSVC (1.88 or later), Python 3.11, Git, Visual Studio 2022 Build Tools with Desktop C++ and Windows SDK 10. The batch script assumes the default Build Tools location. Install NSIS 3 with makensis on PATH for the optional installer.

The source snapshot includes the native client, simulation, replay analysis, room server and editors. The private development workspace, game installation, local cache and server configuration are excluded. This alpha is **not a source-only bootstrap**. Download the [Alpha 7.1 standalone EXE](https://github.com/Onikri/TankField/releases/download/v0.1.0-alpha.7.1/TankField.exe) to your Downloads folder. The preparation step checks the exact file hash and copies the engine tables and both UI catalogs (heroes and talents) from that build without running it. Do not use the setup program for this step.

## PowerShell from the checkout root

```powershell
git clone https://github.com/ladislav-zezula/CascLib.git .native-sdk/vendor/CascLib
git -C .native-sdk/vendor/CascLib checkout --detach 4d6258f1986c923e3e462eb73ba6fd8ce435a4a3
python tools/community/prepare.py "$HOME/Downloads/TankField.exe"
cargo fetch --locked
.\docs\handover\client_standalone.cmd
```

The client is written to `.codex-local/standalone/TankField.exe`. To package a build, run `.\tools\community\build.cmd`. This invokes the client build and NSIS and writes to `portable-dist/Community`. The client reads assets from a local Heroes of the Storm installation. Online services may be unavailable on self-built clients.

## Source layout

* `native/hots-native-app` contains the Windows UI, scenario tools and map editor.
* `engine/hots-engine/src/play` hosts the simulation. The large raw and auto directories contain generated Rust modules compiled in groups by `decomp/scripts/port/shards.py`.
* `engine/hots-replay-core` and `native/replay-analytics` handle replay data and analysis.
* `native/hots-room` contains room networking.
* [CascLib notice](CascLib-LICENSE.txt)

Please keep issues focused on this alpha. Do not upload game data, personal replays or credentials to public issues.

## Release packaging and attribution

The client embeds both texts from `tools/community`. Keep `CPAL-1.0.txt` identical to [LICENSE](../LICENSE) and `CascLib-LICENSE.txt` identical to [the third-party notice](CascLib-LICENSE.txt). Setup displays CPAL and installs both files even when the guide is disabled. Compare the graphical startup notices with [Exhibit B](../NOTICE). Preserve the notices in source distributions, document changes, provide the corresponding covered source under CPAL and identify its location in the binary distribution. Review Sections 3, 14 and 15 before distribution or external deployment.
