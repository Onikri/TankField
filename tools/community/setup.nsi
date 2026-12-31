Unicode True
!include "MUI2.nsh"
!define APPKEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\TankFieldCommunity"
!define DIST "..\..\portable-dist\Community"
Name "Tank Field"
OutFile "${DIST}\TankField-Setup.exe"
InstallDir "$LOCALAPPDATA\Programs\Tank Field"
RequestExecutionLevel user
SetCompressor /FINAL zlib
BrandingText "Tank Field"
!define MUI_WELCOMEPAGE_TITLE "Установка Tank Field"
!define MUI_WELCOMEPAGE_TEXT "Для запуска нужна установленная Heroes of the Storm. Клиент читает данные игры и хранит настройки отдельно.$\r$\n$\r$\nЗакройте Tank Field перед обновлением."
!define MUI_FINISHPAGE_RUN "$INSTDIR\TankField.exe"
!define MUI_FINISHPAGE_RUN_TEXT "Запустить Tank Field"
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "Russian"
Section
  SetShellVarContext current
  SetOutPath "$INSTDIR"
  File "${DIST}\TankField.exe"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  CreateShortcut "$SMPROGRAMS\Tank Field.lnk" "$INSTDIR\TankField.exe"
  WriteRegStr HKCU "${APPKEY}" "DisplayName" "Tank Field"
  WriteRegStr HKCU "${APPKEY}" "DisplayIcon" "$INSTDIR\TankField.exe"
  WriteRegStr HKCU "${APPKEY}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegDWORD HKCU "${APPKEY}" "NoModify" 1
  WriteRegDWORD HKCU "${APPKEY}" "NoRepair" 1
SectionEnd
Section "Uninstall"
  SetShellVarContext current
  Delete "$INSTDIR\TankField.exe"
  IfFileExists "$INSTDIR\TankField.exe" 0 +3
    MessageBox MB_OK "Закройте Tank Field и повторите удаление." /SD IDOK
    Abort
  Delete "$SMPROGRAMS\Tank Field.lnk"
  DeleteRegKey HKCU "${APPKEY}"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
SectionEnd
