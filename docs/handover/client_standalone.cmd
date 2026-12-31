@echo off
rem The client for a computer that has only the installed game: one exe, nothing beside it.
rem   docs\handover\client_standalone.cmd  ->  .codex-local\standalone\TankField.exe
rem Inside: the engine, its image without the program's code (decomp\scripts\port\pack_image.py), the C library, the address of the rooms' server
rem (.codex-local\standalone\server.txt, one line HOST:PORT//FINGERPRINT; the password is never in it). See docs\handover\other-computers.md.
for /f "usebackq tokens=*" %%i in (`"%ProgramFiles(x86)%\Microsoft Visual Studio\Installer\vswhere.exe" -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath`) do set "TF_VS=%%i"
if not defined TF_VS exit /b 1
call "%TF_VS%\VC\Auxiliary\Build\vcvars64.bat" >nul || exit /b 1
cd /d "%~dp0..\.."
set "PYTHONUTF8=1"
set "CARGO_NET_OFFLINE=false"
rem Its own folder of the engine's crates: others build play.exe in target-live, and two at a time spoil each other's libraries.
if not defined PLAY_TARGET set "PLAY_TARGET=client"
if not exist .codex-local\standalone\image.pack python -B decomp\scripts\port\pack_image.py || exit /b 1
rem CascLib for a program with the C library inside (the project's usual client uses ReleaseUD, scripts\build-native.ps1).
if not exist .native-sdk\vendor\CascLib\bin\CascLib\x64\ReleaseUS\CascLibRUS.lib (msbuild .native-sdk\vendor\CascLib\CascLib.vcxproj /t:Build /p:Configuration=ReleaseUS /p:Platform=x64 /p:WholeProgramOptimization=false /p:WindowsTargetPlatformVersion=10.0 /m /v:minimal || exit /b 1)
if not defined TF_ENGINE_JOBS set "TF_ENGINE_JOBS=12"
if defined TF_CARGO_ENGINE (python -B tools\community\ci_engine.py || exit /b 1) else if not defined TANK_FIELD_KEEP_ENGINE (python -B decomp\scripts\port\shards.py engine --jobs %TF_ENGINE_JOBS% || exit /b 1)
set "CARGO_TARGET_DIR=%CD%\.codex-local\cargo-target-engine"
set "CARGO_PROFILE_RELEASE_LTO=off"
if not defined CARGO_PROFILE_RELEASE_CODEGEN_UNITS set "CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16"
set "TANK_FIELD_ENGINE=%CD%\.codex-local\port\target-%PLAY_TARGET%\release"
set "TANK_FIELD_IMAGE=%CD%\.codex-local\standalone\image.pack"
if exist .codex-local\standalone\server.txt set /p TANK_FIELD_SERVER=<.codex-local\standalone\server.txt
rem The project's folder is not to be read out of the program: paths of its sources begin with "src". (--config: RUSTFLAGS takes no spaces.)
set "FLAGS=target.x86_64-pc-windows-msvc.rustflags=['-C','target-feature=+crt-static','--remap-path-prefix=%CD%=src']"
if defined TF_CARGO_ENGINE (
    set "TANK_FIELD_ENGINE="
    cargo build --offline --release -p tank-field-native --bin tank-field-native --features standalone --target x86_64-pc-windows-msvc --config "%FLAGS%" || exit /b 1
) else (
cargo rustc --release -p tank-field-native --bin tank-field-native --features standalone --target x86_64-pc-windows-msvc --config "%FLAGS%" -- --extern "hots_play=%TANK_FIELD_ENGINE%\libhots_play.rlib" -L "dependency=%TANK_FIELD_ENGINE%\deps" || exit /b 1
)
copy /y "%CARGO_TARGET_DIR%\x86_64-pc-windows-msvc\release\tank-field-native.exe" .codex-local\standalone\TankField.exe >nul
for %%f in (.codex-local\standalone\TankField.exe) do echo TankField.exe: %%~zf bytes
