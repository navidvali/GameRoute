Unicode True
!include "MUI2.nsh"
!include "x64.nsh"
!include "LogicLib.nsh"

!define APPKEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\GameRoute"
Name "GameRoute ${VERSION}"
OutFile "${OUTPUT}"
InstallDir "$LOCALAPPDATA\Programs\GameRoute"
RequestExecutionLevel user
SetCompressor /SOLID lzma
SetCompressorDictSize 16
ShowInstDetails show
ShowUninstDetails show
VIProductVersion "${VERSION}.0"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "ProductVersion" "${VERSION}"
VIAddVersionKey "ProductName" "GameRoute"
VIAddVersionKey "FileDescription" "GameRoute x64 setup"
VIAddVersionKey "LegalCopyright" "GameRoute contributors"
!define MUI_ICON "${ICON}"
!define MUI_UNICON "${ICON}"
!define MUI_ABORTWARNING
!define MUI_WELCOMEPAGE_TITLE "GameRoute ${VERSION}"
!define MUI_WELCOMEPAGE_TEXT "Install the x64 desktop app and command-line tool for your Windows account.$\r$\n$\r$\nClose any running copy before updating. The desktop requires the Microsoft Edge WebView2 Runtime.$\r$\n$\r$\nYour existing profiles and local test history will be kept."
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN "$INSTDIR\GameRoute.exe"
!define MUI_FINISHPAGE_RUN_TEXT "Open GameRoute"
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

Function .onInit
  ${IfNot} ${RunningX64}
    MessageBox MB_ICONSTOP "GameRoute requires a 64-bit Windows installation." /SD IDOK
    Abort
  ${EndIf}
  SetShellVarContext current
FunctionEnd

Section "GameRoute"
  SetOutPath "$INSTDIR"
  SetOverwrite on
  File /r "${STAGE}\*"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  CreateShortCut "$SMPROGRAMS\GameRoute.lnk" "$INSTDIR\GameRoute.exe"
  WriteRegStr HKCU "${APPKEY}" "DisplayName" "GameRoute"
  WriteRegStr HKCU "${APPKEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${APPKEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${APPKEY}" "DisplayIcon" "$INSTDIR\GameRoute.exe"
  WriteRegStr HKCU "${APPKEY}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegStr HKCU "${APPKEY}" "QuietUninstallString" '"$INSTDIR\Uninstall.exe" /S'
  WriteRegDWORD HKCU "${APPKEY}" "NoModify" 1
  WriteRegDWORD HKCU "${APPKEY}" "NoRepair" 1
SectionEnd

Section "Uninstall"
  SetShellVarContext current
  Delete "$SMPROGRAMS\GameRoute.lnk"
  ; Remove only the files shipped by this version. Keep user data and unknown files.
  !include "${CLEANUP}"
  Delete "$INSTDIR\Uninstall.exe"
  DeleteRegKey HKCU "${APPKEY}"
  RMDir "$INSTDIR"
SectionEnd
