Unicode true
!include "MUI2.nsh"
!ifndef VERSION
!define VERSION "0.2.0"
!endif
!ifndef BIN
!define BIN "..\target\release\simlecraft.exe"
!endif
!ifndef NOTICES
!define NOTICES "..\target\ThirdParty.txt"
!endif
!define UNINSTALL_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\Simlecraft"
Name "Simlecraft"
OutFile "..\dist\Simlecraft-${VERSION}-Windows-x64.exe"
InstallDir "$LOCALAPPDATA\Programs\Simlecraft"
RequestExecutionLevel user
SetCompressor /SOLID lzma
!define MUI_ICON "Simlecraft.ico"
!define MUI_UNICON "Simlecraft.ico"
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "Russian"
!insertmacro MUI_LANGUAGE "English"

!define WEBVIEW_KEY "Software\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}"
Function .onInit
  ; NSIS uses the 32-bit registry view, including WOW6432Node for HKLM.
  ReadRegStr $0 HKLM "${WEBVIEW_KEY}" "pv"
  StrCmp $0 "" checkUser
  StrCmp $0 "0.0.0.0" checkUser found
  checkUser:
  ReadRegStr $0 HKCU "${WEBVIEW_KEY}" "pv"
  StrCmp $0 "" missing
  StrCmp $0 "0.0.0.0" missing found
  missing:
  MessageBox MB_YESNO|MB_ICONEXCLAMATION "Для окна Simlecraft нужен Microsoft Edge WebView2 Runtime. Открыть страницу загрузки Microsoft? После установки повторно запустите этот файл." /SD IDNO IDNO cancel
  ExecShell "open" "https://developer.microsoft.com/microsoft-edge/webview2/"
  cancel:
  Abort
  found:
FunctionEnd

Section
  SetOutPath "$INSTDIR"
  File /oname=Simlecraft.exe "${BIN}"
  !ifdef WEBVIEW_LOADER
    File /oname=WebView2Loader.dll "${WEBVIEW_LOADER}"
  !endif
  File "Simlecraft.ico"
  File "..\LICENSE"
  File "..\ui\OFL.txt"
  File /oname=ThirdParty.txt "${NOTICES}"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  CreateShortcut "$SMPROGRAMS\Simlecraft.lnk" "$INSTDIR\Simlecraft.exe" "" "$INSTDIR\Simlecraft.ico"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayName" "Simlecraft"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayIcon" "$INSTDIR\Simlecraft.ico"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
SectionEnd

Section "Uninstall"
  Delete "$SMPROGRAMS\Simlecraft.lnk"
  Delete "$INSTDIR\Simlecraft.exe"
  Delete "$INSTDIR\WebView2Loader.dll"
  Delete "$INSTDIR\Simlecraft.ico"
  Delete "$INSTDIR\LICENSE"
  Delete "$INSTDIR\OFL.txt"
  Delete "$INSTDIR\ThirdParty.txt"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
  DeleteRegKey HKCU "${UNINSTALL_KEY}"
SectionEnd
