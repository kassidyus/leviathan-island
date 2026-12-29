; Установщик LEVIATHAN Island. Ставится для текущего пользователя, права администратора не нужны.
Unicode true
!include MUI2.nsh
!include LogicLib.nsh
!ifndef VERSION
  !define VERSION "1.0.0"
!endif
!ifndef BIN
  !define BIN "..\target\release\LEVIATHAN-Island.exe"
!endif
!define APP "LEVIATHAN Island"
!define EXE "LEVIATHAN-Island.exe"
!define UN "Software\Microsoft\Windows\CurrentVersion\Uninstall\LEVIATHAN Island"
!define RUNKEY "Software\Microsoft\Windows\CurrentVersion\Run"

Name "${APP}"
OutFile "LEVIATHAN-Island-Setup.exe"
InstallDir "$LOCALAPPDATA\Programs\LEVIATHAN Island"
InstallDirRegKey HKCU "${UN}" "InstallLocation"
RequestExecutionLevel user
SetCompressor /SOLID lzma
BrandingText "KASSIDY"
ManifestDPIAware true
VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "${APP}"
VIAddVersionKey "FileDescription" "Установка ${APP}"
VIAddVersionKey "CompanyName" "KASSIDY"
VIAddVersionKey "LegalCopyright" "KASSIDY"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "ProductVersion" "${VERSION}"

!define MUI_ICON "..\assets\icon.ico"
!define MUI_UNICON "..\assets\icon.ico"
!define MUI_BGCOLOR 050507
!define MUI_TEXTCOLOR F4F2ED
!define MUI_WELCOMEFINISHPAGE_BITMAP "side.bmp"
!define MUI_UNWELCOMEFINISHPAGE_BITMAP "side.bmp"
!define MUI_HEADERIMAGE
!define MUI_HEADERIMAGE_RIGHT
!define MUI_HEADERIMAGE_BITMAP "head.bmp"
!define MUI_HEADERIMAGE_UNBITMAP "head.bmp"
!define MUI_INSTFILESPAGE_COLORS "F4F2ED 121215"
!define MUI_INSTFILESPAGE_PROGRESSBAR "smooth"
!define MUI_ABORTWARNING
!define MUI_COMPONENTSPAGE_NODESC
!define MUI_COMPONENTSPAGE_TEXT_TOP "Всё нужное уже отмечено, можно просто нажать «Далее»."
!define MUI_COMPONENTSPAGE_TEXT_COMPLIST "Что поставить:"
!define MUI_WELCOMEPAGE_TITLE "LEVIATHAN Island"
!define MUI_WELCOMEPAGE_TEXT "Остров сверху экрана: музыка, буфер, снимки, голосовой перевод, заметки, погода и датчики.$\r$\n$\r$\nНажми «Далее», дальше всё поставится само. Модель речи скачивается минуту-две, смотря какой интернет."
!define MUI_FINISHPAGE_TITLE "Готово"
!define MUI_FINISHPAGE_TEXT "Остров появится сверху по центру экрана. Нажми на него, чтобы открыть, или используй Ctrl+Shift+F9."
!define MUI_FINISHPAGE_RUN "$INSTDIR\${EXE}"
!define MUI_FINISHPAGE_RUN_TEXT "Запустить LEVIATHAN Island"

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_COMPONENTS
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "Russian"

; Попросить работающий остров закрыться и подождать его.
!macro CLOSEAPP
  StrCpy $1 0
  ${Do}
    FindWindow $0 "LEVIATHAN-Island"
    ${If} $0 == 0
      ${ExitDo}
    ${EndIf}
    ${If} $1 == 0
      SendMessage $0 16 0 0 /TIMEOUT=3000
    ${EndIf}
    IntOp $1 $1 + 1
    Sleep 250
  ${LoopUntil} $1 > 32
  Sleep 400
!macroend

Section "Программа" S1
  SectionIn RO
  !insertmacro CLOSEAPP
  SetOutPath "$INSTDIR"
  File "/oname=${EXE}" "${BIN}"
  File "..\assets\whisper.exe"
  File "..\assets\sherpa.exe"
  File "..\assets\onnxruntime.dll"
  File "..\THIRD-PARTY.txt"
  File "..\LICENSE.txt"
  Delete "$INSTDIR\LICENSES.txt"
  WriteUninstaller "$INSTDIR\uninstall.exe"
  CreateShortcut "$SMPROGRAMS\${APP}.lnk" "$INSTDIR\${EXE}"
  WriteRegStr HKCU "${UN}" "DisplayName" "${APP}"
  WriteRegStr HKCU "${UN}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UN}" "Publisher" "KASSIDY"
  WriteRegStr HKCU "${UN}" "DisplayIcon" "$INSTDIR\${EXE}"
  WriteRegStr HKCU "${UN}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UN}" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegStr HKCU "${UN}" "QuietUninstallString" '"$INSTDIR\uninstall.exe" /S'
  WriteRegDWORD HKCU "${UN}" "NoModify" 1
  WriteRegDWORD HKCU "${UN}" "NoRepair" 1
  WriteRegDWORD HKCU "${UN}" "EstimatedSize" 31000
SectionEnd

; Тихая установка — это обновление: выбор человека (ярлык, автозапуск) не трогаем.
Section "Ярлык на рабочем столе" S2
  ${IfNot} ${Silent}
    CreateShortcut "$DESKTOP\${APP}.lnk" "$INSTDIR\${EXE}"
  ${EndIf}
SectionEnd

Section "Запускать вместе с Windows" S3
  ${IfNot} ${Silent}
    WriteRegStr HKCU "${RUNKEY}" "LEVIATHAN Island" '"$INSTDIR\${EXE}"'
  ${EndIf}
SectionEnd

Section "Модель русской и английской речи для перевода, 167 МБ" S4
  AddSize 241602
  ${IfNot} ${Silent}
    FindWindow $0 "#32770" "" $HWNDPARENT
    GetDlgItem $1 $0 1004
    GetDlgItem $2 $0 1006
    ExecWait '"$INSTDIR\${EXE}" --get-model $1 $2' $3
    ${If} $3 != 0
      MessageBox MB_OK|MB_ICONINFORMATION "Модель речи не скачалась, проверь интернет. Остальное установлено, а модель можно докачать позже на вкладке «Перевод»."
    ${EndIf}
  ${EndIf}
SectionEnd

; По умолчанию выключено: это драйвер, и Windows спросит права администратора.
Section /o "Датчик температуры процессора (драйвер PawnIO)" S5
  ${IfNot} ${Silent}
    DetailPrint "Ставлю датчик температуры"
    ExecShellWait "runas" "$INSTDIR\${EXE}" "--sensor-on"
  ${EndIf}
SectionEnd

; Чужая программа со своими условиями, поэтому решает человек.
Section /o "VPN Cloudflare WARP (с согласием на его условия)" S6
  ${IfNot} ${Silent}
    DetailPrint "Ставлю Cloudflare WARP"
    ExecWait '"$INSTDIR\${EXE}" --get-warp' $3
    ${If} $3 != 0
      MessageBox MB_OK|MB_ICONINFORMATION "WARP не поставился. Попробовать ещё раз можно в настройках острова."
    ${EndIf}
  ${EndIf}
SectionEnd

Function .onInstSuccess
  ${If} ${Silent}
    Exec '"$INSTDIR\${EXE}"'
  ${EndIf}
FunctionEnd

Section "Uninstall"
  !insertmacro CLOSEAPP
  ExecWait '"$INSTDIR\${EXE}" --uninstall'
  ${If} ${FileExists} "$PROGRAMFILES64\LEVIATHAN Island\sensor.exe"
    ExecShellWait "runas" "$INSTDIR\${EXE}" "--sensor-off"
  ${EndIf}
  Delete "$LOCALAPPDATA\LEVIATHAN Island\speech\model.bin"
  Delete "$LOCALAPPDATA\LEVIATHAN Island\speech\model.part"
  Delete "$LOCALAPPDATA\LEVIATHAN Island\speech\ru.part"
  Delete "$LOCALAPPDATA\LEVIATHAN Island\speech\ru4.part"
  RMDir /r "$LOCALAPPDATA\LEVIATHAN Island\speech\ru4"
  RMDir /r "$LOCALAPPDATA\LEVIATHAN Island\speech\ru"
  RMDir "$LOCALAPPDATA\LEVIATHAN Island\speech"
  Delete "$INSTDIR\${EXE}"
  Delete "$INSTDIR\whisper.exe"
  Delete "$INSTDIR\sherpa.exe"
  Delete "$INSTDIR\onnxruntime.dll"
  Delete "$INSTDIR\LICENSES.txt"
  Delete "$INSTDIR\LICENSE.txt"
  Delete "$INSTDIR\THIRD-PARTY.txt"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\${APP}.lnk"
  Delete "$DESKTOP\${APP}.lnk"
  DeleteRegKey HKCU "${UN}"
  ${IfNot} ${Silent}
    MessageBox MB_YESNO|MB_ICONQUESTION|MB_DEFBUTTON2 "Удалить и настройки с заметками? Снимки в «Изображениях» останутся в любом случае." IDNO keep
    RMDir /r "$LOCALAPPDATA\LEVIATHAN Island"
    keep:
  ${EndIf}
SectionEnd
