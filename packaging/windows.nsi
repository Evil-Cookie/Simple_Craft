Unicode true
!include "MUI2.nsh"
!ifndef VERSION
!define VERSION "0.1.0"
!endif
!ifndef BIN
!define BIN "..\target\release\simlecraft.exe"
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

Section
  SetOutPath "$INSTDIR"
  File /oname=Simlecraft.exe "${BIN}"
  File "Simlecraft.ico"
  File "..\LICENSE"
  File "..\ui\OFL.txt"
  File "..\target\ThirdParty.txt"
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
  Delete "$INSTDIR\Simlecraft.ico"
  Delete "$INSTDIR\LICENSE"
  Delete "$INSTDIR\OFL.txt"
  Delete "$INSTDIR\ThirdParty.txt"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
  DeleteRegKey HKCU "${UNINSTALL_KEY}"
SectionEnd
