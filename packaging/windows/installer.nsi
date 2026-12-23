; Crumpet Market's installer for Windows, made by makensis in the release (see
; .github/workflows/release.yml):
;
;   makensis -DVERSION=0.10.2 -DSOURCE=<folder> -DOUT=<file.exe> packaging/windows/installer.nsi
;
; <folder> holds crumpet-market.exe, the Visual C++ runtime beside it (vcruntime140.dll,
; vcruntime140_1.dll, msvcp140.dll: Windows 10 and Server have none of their own), and
; README.md, LICENSE and THIRD-PARTY-NOTICES.md.
;
; For the person alone, with no administrator's password: into
; %LOCALAPPDATA%\Programs\Crumpet Market, with a Start menu entry, and in Windows'
; list of installed apps (HKCU) to uninstall from. Run again over a copy that is open
; (Crumpet Market updating itself runs it with /S), it moves the running program's file
; aside, which Windows allows where it does not allow writing over it, and starts the
; new one when it is done.
;
; Its name is the one the bare program had (crumpet-market-...-x86_64-windows.exe), so a
; copy that ran from that file finds it as its update and opens it. That copy is left
; where it was: the person's own file.
;
; Uninstalling removes the program and its Start menu entry; the person's settings and
; library (%APPDATA%\crumpet, %LOCALAPPDATA%\crumpet) stay unless they tick that they
; should go too. The apps Crumpet Market installed are theirs, and stay.

Unicode true
!ifndef VERSION
  !error "VERSION is not set"
!endif
!ifndef SOURCE
  !error "SOURCE is not set"
!endif
!ifndef OUT
  !define OUT "crumpet-market-setup.exe"
!endif

!define NAME "Crumpet Market"
!define PROGRAM "crumpet-market.exe"
!define UNINSTALL_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\CrumpetMarket"

Name "${NAME}"
OutFile "${OUT}"
RequestExecutionLevel user
InstallDir "$LOCALAPPDATA\Programs\Crumpet Market"
SetCompressor /SOLID lzma
ManifestDPIAware true

VIProductVersion "${VERSION}.0"
VIAddVersionKey /LANG=0 "ProductName" "${NAME}"
VIAddVersionKey /LANG=0 "ProductVersion" "${VERSION}"
VIAddVersionKey /LANG=0 "FileVersion" "${VERSION}"
VIAddVersionKey /LANG=0 "FileDescription" "${NAME} installer"
VIAddVersionKey /LANG=0 "LegalCopyright" "GPL-3.0-only"

!include "MUI2.nsh"
!include "FileFunc.nsh"

!define MUI_FINISHPAGE_RUN "$INSTDIR\${PROGRAM}"
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_COMPONENTS
!insertmacro MUI_UNPAGE_INSTFILES

; The twelve languages Crumpet Market speaks; Windows' own picks the one used.
!insertmacro MUI_LANGUAGE "English"
!insertmacro MUI_LANGUAGE "German"
!insertmacro MUI_LANGUAGE "French"
!insertmacro MUI_LANGUAGE "Spanish"
!insertmacro MUI_LANGUAGE "PortugueseBR"
!insertmacro MUI_LANGUAGE "Italian"
!insertmacro MUI_LANGUAGE "Russian"
!insertmacro MUI_LANGUAGE "SimpChinese"
!insertmacro MUI_LANGUAGE "Japanese"
!insertmacro MUI_LANGUAGE "Korean"
!insertmacro MUI_LANGUAGE "Hindi"
!insertmacro MUI_LANGUAGE "Arabic"

LangString KeepData ${LANG_ENGLISH} "Also remove your settings and library"
LangString KeepData ${LANG_GERMAN} "Auch deine Einstellungen und Bibliothek entfernen"
LangString KeepData ${LANG_FRENCH} "Supprimer aussi vos réglages et votre bibliothèque"
LangString KeepData ${LANG_SPANISH} "Quitar también tus ajustes y tu biblioteca"
LangString KeepData ${LANG_PORTUGUESEBR} "Remover também as suas configurações e a sua biblioteca"
LangString KeepData ${LANG_ITALIAN} "Rimuovi anche le impostazioni e la libreria"
LangString KeepData ${LANG_RUSSIAN} "Удалить также ваши настройки и библиотеку"
LangString KeepData ${LANG_SIMPCHINESE} "同时删除你的设置和资料库"
LangString KeepData ${LANG_JAPANESE} "設定とライブラリも削除する"
LangString KeepData ${LANG_KOREAN} "설정과 라이브러리도 삭제"
LangString KeepData ${LANG_HINDI} "अपनी सेटिंग्स और लाइब्रेरी भी हटाएँ"
LangString KeepData ${LANG_ARABIC} "أزِل إعداداتك ومكتبتك أيضًا"

; One of the program's own files, moved aside where it is there, so that the new one
; can be written: a running program's file, and a library it has loaded, can be
; renamed but not written over (written over, the silent installer retried for good).
; What an earlier update moved aside goes first, where nothing has it open any more.
!macro Aside NAME
  Delete "$INSTDIR\${NAME}.old"
  Delete "$INSTDIR\${NAME}.old2"
  IfFileExists "$INSTDIR\${NAME}" 0 +4
    Rename "$INSTDIR\${NAME}" "$INSTDIR\${NAME}.old"
    IfFileExists "$INSTDIR\${NAME}" 0 +2
      Rename "$INSTDIR\${NAME}" "$INSTDIR\${NAME}.old2"
!macroend

!macro Gone NAME
  Delete "$INSTDIR\${NAME}"
  Delete "$INSTDIR\${NAME}.old"
  Delete "$INSTDIR\${NAME}.old2"
!macroend

Section "-Program"
  SetOutPath "$INSTDIR"
  !insertmacro Aside "${PROGRAM}"
  !insertmacro Aside "vcruntime140.dll"
  !insertmacro Aside "vcruntime140_1.dll"
  !insertmacro Aside "msvcp140.dll"
  File "${SOURCE}\${PROGRAM}"
  File "${SOURCE}\vcruntime140.dll"
  File "${SOURCE}\vcruntime140_1.dll"
  File "${SOURCE}\msvcp140.dll"
  File "${SOURCE}\README.md"
  File "${SOURCE}\LICENSE"
  File "${SOURCE}\THIRD-PARTY-NOTICES.md"
  WriteUninstaller "$INSTDIR\uninstall.exe"
  CreateShortcut "$SMPROGRAMS\${NAME}.lnk" "$INSTDIR\${PROGRAM}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayName" "${NAME}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "Publisher" "OnCrumpet"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayIcon" "$INSTDIR\${PROGRAM}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegStr HKCU "${UNINSTALL_KEY}" "QuietUninstallString" '"$INSTDIR\uninstall.exe" /S'
  WriteRegStr HKCU "${UNINSTALL_KEY}" "URLInfoAbout" "https://github.com/OnCrumpet/Crumpet-Market"
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoRepair" 1
SectionEnd

; Run silently (an update from Crumpet Market itself), the new copy is started at the
; end; run by the person, the last page offers to start it. winget runs it silently too,
; and passes /NOSTART: a window nobody asked for would open while it updates everything.
Function .onInstSuccess
  IfSilent 0 done
  ${GetParameters} $0
  ClearErrors
  ${GetOptions} $0 "/NOSTART" $1
  IfErrors 0 done
    Exec '"$INSTDIR\${PROGRAM}"'
  done:
FunctionEnd

Section "-un.Program"
  Delete "$SMPROGRAMS\${NAME}.lnk"
  !insertmacro Gone "${PROGRAM}"
  !insertmacro Gone "vcruntime140.dll"
  !insertmacro Gone "vcruntime140_1.dll"
  !insertmacro Gone "msvcp140.dll"
  Delete "$INSTDIR\README.md"
  Delete "$INSTDIR\LICENSE"
  Delete "$INSTDIR\THIRD-PARTY-NOTICES.md"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"
  DeleteRegKey HKCU "${UNINSTALL_KEY}"
SectionEnd

; Not ticked unless the person ticks it.
Section /o "un.$(KeepData)" UnData
  RMDir /r "$APPDATA\crumpet"
  RMDir /r "$LOCALAPPDATA\crumpet"
SectionEnd
