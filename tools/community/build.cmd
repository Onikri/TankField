@echo off
setlocal
cd /d "%~dp0..\.."
call docs\handover\client_standalone.cmd || exit /b 1
if not exist portable-dist\Community mkdir portable-dist\Community
copy /y .codex-local\standalone\TankField.exe portable-dist\Community\TankField.exe >nul || exit /b 1
if not defined MAKENSIS set "MAKENSIS=makensis.exe"
"%MAKENSIS%" tools\community\setup.nsi || exit /b 1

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
