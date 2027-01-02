@echo off
rem The client for a computer that has only the installed game: one exe, nothing beside it.
rem   docs\handover\client_standalone.cmd  ->  .codex-local\standalone\TankField.exe
rem Inside: the engine, its image without the program's code (decomp\scripts\port\pack_image.py), the C library, the address of the rooms' server
rem (.codex-local\standalone\server.txt, one line HOST:PORT//FINGERPRINT; the password is never in it). See docs\handover\other-computers.md.
call "C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\VC\Auxiliary\Build\vcvars64.bat" >nul
cd /d "%~dp0..\.."
set "PYTHONUTF8=1"
set "CARGO_NET_OFFLINE=false"
rem Its own folder of the engine's crates: others build play.exe in target-live, and two at a time spoil each other's libraries.
if not defined PLAY_TARGET set "PLAY_TARGET=client"
if not exist .codex-local\standalone\image.pack python -B decomp\scripts\port\pack_image.py || exit /b 1
rem CascLib for a program with the C library inside (the project's usual client uses ReleaseUD, scripts\build-native.ps1).
if not exist .native-sdk\vendor\CascLib\bin\CascLib\x64\ReleaseUS\CascLibRUS.lib (msbuild .native-sdk\vendor\CascLib\CascLib.vcxproj /t:Build /p:Configuration=ReleaseUS /p:Platform=x64 /p:WholeProgramOptimization=false /p:WindowsTargetPlatformVersion=10.0 /m /v:minimal || exit /b 1)
if not defined TANK_FIELD_KEEP_ENGINE (python -B decomp\scripts\port\shards.py engine --jobs 12 || exit /b 1)
set "CARGO_TARGET_DIR=%CD%\.codex-local\cargo-target-engine"
set "CARGO_PROFILE_RELEASE_LTO=off"
if not defined CARGO_PROFILE_RELEASE_CODEGEN_UNITS set "CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16"
set "TANK_FIELD_ENGINE=%CD%\.codex-local\port\target-%PLAY_TARGET%\release"
set "TANK_FIELD_IMAGE=%CD%\.codex-local\standalone\image.pack"
if exist .codex-local\standalone\server.txt set /p TANK_FIELD_SERVER=<.codex-local\standalone\server.txt
rem The project's folder is not to be read out of the program: paths of its sources begin with "src". (--config: RUSTFLAGS takes no spaces.)
set "FLAGS=target.x86_64-pc-windows-msvc.rustflags=['-C','target-feature=+crt-static','--remap-path-prefix=%CD%=src']"
cargo rustc --release -p tank-field-native --bin tank-field-native --features standalone --target x86_64-pc-windows-msvc --config "%FLAGS%" -- --extern "hots_play=%TANK_FIELD_ENGINE%\libhots_play.rlib" -L "dependency=%TANK_FIELD_ENGINE%\deps" || exit /b 1
copy /y "%CARGO_TARGET_DIR%\x86_64-pc-windows-msvc\release\tank-field-native.exe" .codex-local\standalone\TankField.exe >nul
for %%f in (.codex-local\standalone\TankField.exe) do echo TankField.exe: %%~zf bytes

rem SPDX-License-Identifier: CPAL-1.0
rem The contents of this file are subject to the Common Public Attribution License Version 1.0 (the
rem "License"); you may not use this file except in compliance with the License. You may obtain a
rem copy of the License at https://github.com/Onikri/TankField/blob/main/LICENSE. The License is
rem based on the Mozilla Public License Version 1.1 but Sections 14 and 15 have been added to cover
rem use of software over a computer network and provide for limited attribution for the Original
rem Developer. In addition, Exhibit A has been modified to be consistent with Exhibit B.
rem Software distributed under the License is distributed on an "AS IS" basis, WITHOUT WARRANTY OF
rem ANY KIND, either express or implied. See the License for the specific language governing rights
rem and limitations under the License.
rem The Original Code is Tank Field (the original project code by Onikri).
rem The Initial Developer of the Original Code is Onikri.
rem All portions of the code written by Onikri are Copyright (c) 2026-2027 Onikri.
rem All Rights Reserved.
