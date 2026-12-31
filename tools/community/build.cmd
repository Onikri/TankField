@echo off
setlocal
cd /d "%~dp0..\.."
call docs\handover\client_standalone.cmd || exit /b 1
if not exist portable-dist\Community mkdir portable-dist\Community
copy /y .codex-local\standalone\TankField.exe portable-dist\Community\TankField.exe >nul || exit /b 1
if not defined MAKENSIS set "MAKENSIS=makensis.exe"
"%MAKENSIS%" tools\community\setup.nsi || exit /b 1
