Unicode True
!include "MUI2.nsh"
!include "FileFunc.nsh"
!include "LogicLib.nsh"
!include "Sections.nsh"
!include "nsDialogs.nsh"
!ifndef APPKEY
!define APPKEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\TankFieldCommunity"
!endif
!ifndef APPNAME
!define APPNAME "Tank Field"
!endif
!ifndef DIST
!define DIST "..\..\portable-dist\Community"
!endif
Name "${APPNAME}"
OutFile "${DIST}\TankField-Setup.exe"
InstallDir "$LOCALAPPDATA\Programs\Tank Field"
RequestExecutionLevel user
SetCompressor /FINAL zlib
BrandingText "Tank Field   /   Alpha 7.1"
VIProductVersion "0.1.7.1"
VIAddVersionKey /LANG=1049 "ProductName" "Tank Field"
VIAddVersionKey /LANG=1049 "FileDescription" "Установщик Tank Field"
VIAddVersionKey /LANG=1049 "FileVersion" "0.1.7.1"
VIAddVersionKey /LANG=1049 "ProductVersion" "0.1.7.1"
VIAddVersionKey /LANG=1049 "LegalCopyright" "Onikri"

Var Previous
Var Theme
Var Choice
Var SettingsDir

!define MUI_ICON "tank.ico"
!define MUI_UNICON "tank.ico"
!define MUI_WELCOMEFINISHPAGE_BITMAP "wizard.bmp"
!define MUI_HEADERIMAGE
!define MUI_HEADERIMAGE_RIGHT
!define MUI_HEADERIMAGE_BITMAP "header.bmp"
!define MUI_ABORTWARNING
!define MUI_WELCOMEPAGE_TITLE "Установка Tank Field"
!define MUI_WELCOMEPAGE_TEXT "Для запуска нужна установленная Heroes of the Storm.$\r$\n$\r$\nВыберите папку программы, ярлыки и тему первого запуска. Карты, сценарии и настройки хранятся отдельно в профиле Windows.$\r$\n$\r$\nПеред обновлением закройте Tank Field."
!define MUI_COMPONENTSPAGE_TEXT_TOP "Выберите, что установить. Для работы нужен только клиент."
!define MUI_FINISHPAGE_RUN "$INSTDIR\TankField.exe"
!define MUI_FINISHPAGE_RUN_TEXT "Запустить Tank Field"
!define MUI_FINISHPAGE_RUN_NOTCHECKED
!define MUI_FINISHPAGE_SHOWREADME "$INSTDIR\Guide.txt"
!define MUI_FINISHPAGE_SHOWREADME_TEXT "Открыть руководство"
!define MUI_FINISHPAGE_SHOWREADME_NOTCHECKED

!insertmacro MUI_PAGE_WELCOME
!define MUI_PAGE_CUSTOMFUNCTION_PRE DirectoryPage
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_COMPONENTS
Page custom ThemePage SaveTheme
!insertmacro MUI_PAGE_INSTFILES
!define MUI_PAGE_CUSTOMFUNCTION_SHOW FinishPage
!insertmacro MUI_PAGE_FINISH
!define MUI_UNCONFIRMPAGE_TEXT_TOP "Удалить клиент и созданные установщиком ярлыки? Карты, сценарии и настройки останутся в профиле Windows."
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "Russian"

Function .onInit
  SetShellVarContext current
  ReadRegStr $Previous HKCU "${APPKEY}" "InstallLocation"
  ${If} $Previous == ""
    ReadRegStr $0 HKCU "${APPKEY}" "DisplayIcon"
    ${If} $0 != ""
      ${GetParent} "$0" $Previous
    ${EndIf}
  ${EndIf}
  ${If} $Previous != ""
    StrCpy $INSTDIR "$Previous"
  ${EndIf}
  ReadEnvStr $SettingsDir "TANK_FIELD_DATA_DIR"
  ${If} $SettingsDir == ""
    StrCpy $SettingsDir "$LOCALAPPDATA\TankField"
  ${EndIf}
  StrCpy $Theme "Затмение"
FunctionEnd

Function DirectoryPage
  ${If} $Previous != ""
    MessageBox MB_OK "Обновление в папке $Previous. Для смены папки сначала удалите установленную копию через параметры Windows." /SD IDOK
    Abort
  ${EndIf}
FunctionEnd

Function ThemePage
  IfFileExists "$SettingsDir\theme.txt" skip
  !insertmacro MUI_HEADER_TEXT "Внешний вид" "Выберите тему для первого запуска."
  nsDialogs::Create 1018
  Pop $0
  StrCmp $0 error skip
  ${NSD_CreateLabel} 0 5u 100% 24u "В клиенте можно изменить тему в любой момент через Настройки → Внешний вид."
  Pop $0
  ${NSD_CreateDropList} 0 36u 75% 90u ""
  Pop $Choice
  ${NSD_CB_AddString} $Choice "Затмение"
  ${NSD_CB_AddString} $Choice "Тёмная"
  ${NSD_CB_AddString} $Choice "Светлая"
  ${NSD_CB_SelectString} $Choice "$Theme"
  nsDialogs::Show
  Return
  skip:
  Abort
FunctionEnd

Function SaveTheme
  ${NSD_GetText} $Choice $Theme
FunctionEnd

Function .onVerifyInstDir
  ${If} $Previous == ""
    IfFileExists "$INSTDIR\TankField.exe" conflict
    IfFileExists "$INSTDIR\Uninstall.exe" conflict
    IfFileExists "$INSTDIR\Guide.txt" conflict
  ${EndIf}
  Return
  conflict:
  Abort
FunctionEnd

Section "Клиент Tank Field" Core
  SectionIn RO
  ${If} $Previous == ""
    IfFileExists "$INSTDIR\TankField.exe" conflict
    IfFileExists "$INSTDIR\Uninstall.exe" conflict
    IfFileExists "$INSTDIR\Guide.txt" conflict
  ${EndIf}
  ClearErrors
  SetOutPath "$INSTDIR"
  File "${DIST}\TankField.exe"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  IfErrors failed
  WriteRegStr HKCU "${APPKEY}" "DisplayName" "${APPNAME}"
  WriteRegStr HKCU "${APPKEY}" "DisplayVersion" "0.1.0-alpha.7.1"
  WriteRegStr HKCU "${APPKEY}" "Publisher" "Onikri"
  WriteRegStr HKCU "${APPKEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${APPKEY}" "DisplayIcon" "$INSTDIR\TankField.exe"
  WriteRegStr HKCU "${APPKEY}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegStr HKCU "${APPKEY}" "URLInfoAbout" "https://github.com/Onikri/TankField"
  WriteRegDWORD HKCU "${APPKEY}" "NoModify" 1
  WriteRegDWORD HKCU "${APPKEY}" "NoRepair" 1
  IfErrors failed
  ReadRegDWORD $0 HKCU "${APPKEY}" "Desktop"
  StrCmp $0 1 0 +2
    Delete "$DESKTOP\${APPNAME}.lnk"
  ReadRegDWORD $0 HKCU "${APPKEY}" "Guide"
  StrCmp $0 1 0 +2
    Delete "$INSTDIR\Guide.txt"
  ReadRegDWORD $0 HKCU "${APPKEY}" "Menu"
  ${If} ${Errors}
  ${AndIf} $Previous != ""
    StrCpy $0 1
  ${EndIf}
  StrCmp $0 1 0 +2
    Delete "$SMPROGRAMS\${APPNAME}.lnk"
  WriteRegDWORD HKCU "${APPKEY}" "Desktop" 0
  WriteRegDWORD HKCU "${APPKEY}" "Guide" 0
  WriteRegDWORD HKCU "${APPKEY}" "Menu" 0
  IfFileExists "$SettingsDir\theme.txt" done
  ${If} $Theme != "Затмение"
    CreateDirectory "$SettingsDir"
    FileOpen $0 "$SettingsDir\theme.txt" w
    IfErrors failed
    ${If} $Theme == "Светлая"
      FileWrite $0 "light"
    ${Else}
      FileWrite $0 "dark"
    ${EndIf}
    FileClose $0
  ${EndIf}
  done:
  Return
  conflict:
  MessageBox MB_OK|MB_ICONSTOP "В этой папке уже есть файлы программы. Выберите другую папку." /SD IDOK
  SetErrorLevel 2
  Abort
  failed:
  MessageBox MB_OK|MB_ICONSTOP "Не удалось записать файлы или настройки. Проверьте права на папку и закройте клиент." /SD IDOK
  SetErrorLevel 2
  Abort
SectionEnd

Section "Ярлык в меню «Пуск»" StartMenu
  IfFileExists "$SMPROGRAMS\${APPNAME}.lnk" +3
  CreateShortcut "$SMPROGRAMS\${APPNAME}.lnk" "$INSTDIR\TankField.exe" "" "$INSTDIR\Uninstall.exe" 0
  WriteRegDWORD HKCU "${APPKEY}" "Menu" 1
SectionEnd
Section /o "Ярлык на рабочем столе" DesktopLink
  IfFileExists "$DESKTOP\${APPNAME}.lnk" +3
  CreateShortcut "$DESKTOP\${APPNAME}.lnk" "$INSTDIR\TankField.exe" "" "$INSTDIR\Uninstall.exe" 0
  WriteRegDWORD HKCU "${APPKEY}" "Desktop" 1
SectionEnd
Section "Краткая инструкция на русском" Guide
  IfFileExists "$INSTDIR\Guide.txt" +3
  File /oname=Guide.txt "Guide.txt"
  WriteRegDWORD HKCU "${APPKEY}" "Guide" 1
SectionEnd

Function FinishPage
  ${IfNot} ${SectionIsSelected} ${Guide}
    StrCpy $0 $mui.FinishPage.ShowReadme
    ShowWindow $0 ${SW_HIDE}
  ${EndIf}
FunctionEnd

!insertmacro MUI_FUNCTION_DESCRIPTION_BEGIN
  !insertmacro MUI_DESCRIPTION_TEXT ${Core} "Программа для разбора реплеев, тренировок и создания карт."
  !insertmacro MUI_DESCRIPTION_TEXT ${StartMenu} "Добавить Tank Field в список приложений текущего пользователя."
  !insertmacro MUI_DESCRIPTION_TEXT ${DesktopLink} "Добавить ярлык Tank Field на рабочий стол."
  !insertmacro MUI_DESCRIPTION_TEXT ${Guide} "Сохранить памятку по запуску рядом с программой."
!insertmacro MUI_FUNCTION_DESCRIPTION_END

Section "Uninstall"
  SetShellVarContext current
  Delete "$INSTDIR\TankField.exe"
  IfFileExists "$INSTDIR\TankField.exe" 0 +4
    MessageBox MB_OK "Закройте Tank Field и повторите удаление." /SD IDOK
    SetErrorLevel 2
    Abort
  ReadRegDWORD $0 HKCU "${APPKEY}" "Menu"
  StrCmp $0 1 0 +2
    Delete "$SMPROGRAMS\${APPNAME}.lnk"
  ReadRegDWORD $0 HKCU "${APPKEY}" "Desktop"
  StrCmp $0 1 0 +2
    Delete "$DESKTOP\${APPNAME}.lnk"
  ReadRegDWORD $0 HKCU "${APPKEY}" "Guide"
  StrCmp $0 1 0 +2
    Delete "$INSTDIR\Guide.txt"
  DeleteRegKey HKCU "${APPKEY}"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
SectionEnd
