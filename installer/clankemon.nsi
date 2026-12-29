; The installer for Windows. It needs NSIS. It's only for you, so it never asks for an administrator.
; Silent: Clankemon-Setup.exe /S, and also `Uninstall.exe /S`, which keeps your clankemon.
Unicode true
!include MUI2.nsh
!include LogicLib.nsh

!define KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\Clankemon"
Name "Clankemon"
OutFile "${OUT}"
InstallDir "$LOCALAPPDATA\Programs\Clankemon"
InstallDirRegKey HKCU "${KEY}" "InstallLocation"
RequestExecutionLevel user
SetCompressor /SOLID lzma
ManifestDPIAware true
; Windows only takes numbers here, so 1.2.0-rc.1 is 1.2.0.0.
!searchparse "${VERSION}-" "" NUMBERS "-"
VIProductVersion "${NUMBERS}.0"
VIAddVersionKey ProductName "Clankemon"
VIAddVersionKey FileDescription "Clankemon"
VIAddVersionKey FileVersion "${VERSION}"
VIAddVersionKey LegalCopyright "MIT"

!define MUI_ICON "${ICON}"
!define MUI_UNICON "${ICON}"
!define MUI_FINISHPAGE_RUN "$INSTDIR\clankemon.exe"
!define MUI_FINISHPAGE_RUN_TEXT "Choose your first clankemon"
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

; An agent may run our hook at this moment. Windows lets us rename a program that runs, but not replace it.
!macro Replace NAME
  Delete "$INSTDIR\${NAME}.old"
  Rename "$INSTDIR\${NAME}" "$INSTDIR\${NAME}.old"
  File "${FROM}\${NAME}"
  Delete "$INSTDIR\${NAME}.old"
!macroend

Section
  SetOutPath "$INSTDIR"
  ; It saves after everything that happens, so nothing gets lost.
  nsExec::Exec 'taskkill /F /IM clankemon.exe'
  Pop $0
  !insertmacro Replace clankemon.exe
  !insertmacro Replace clankemon-hook.exe
  ; With it, a crash in the log says which functions led there.
  !insertmacro Replace clankemon.pdb
  ; Whose work is in it. Their licenses ask for that.
  !insertmacro Replace THIRD-PARTY-LICENSES.txt
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  CreateShortcut "$SMPROGRAMS\Clankemon.lnk" "$INSTDIR\clankemon.exe"
  WriteRegStr HKCU "${KEY}" "DisplayName" "Clankemon"
  WriteRegStr HKCU "${KEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${KEY}" "DisplayIcon" "$INSTDIR\clankemon.exe"
  WriteRegStr HKCU "${KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${KEY}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegStr HKCU "${KEY}" "QuietUninstallString" '"$INSTDIR\Uninstall.exe" /S'
  WriteRegDWORD HKCU "${KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${KEY}" "NoRepair" 1
  SectionGetSize 0 $0
  WriteRegDWORD HKCU "${KEY}" "EstimatedSize" $0
SectionEnd

Section Uninstall
  nsExec::Exec 'taskkill /F /IM clankemon.exe'
  Pop $0
  ; Your agents would run a program that isn't there anymore, so they're disconnected first.
  DetailPrint "Disconnecting your agents"
  ExecWait '"$INSTDIR\clankemon.exe" --leave' $0
  ${If} $0 <> 0
    MessageBox MB_OK|MB_ICONEXCLAMATION "One of your agents couldn't be disconnected. Its settings still have a hook with clankemon-hook in it. You can take that out." /SD IDOK
  ${EndIf}
  MessageBox MB_YESNO|MB_ICONQUESTION|MB_DEFBUTTON2 "Do you also want to delete all your clankemon? You can't get them back." /SD IDNO IDNO keep
  RMDir /r "$PROFILE\.clankemon"
  keep:
  Delete "$SMPROGRAMS\Clankemon.lnk"
  Delete "$INSTDIR\clankemon.exe"
  Delete "$INSTDIR\clankemon.exe.old"
  Delete "$INSTDIR\clankemon.pdb"
  Delete "$INSTDIR\THIRD-PARTY-LICENSES.txt"
  Delete "$INSTDIR\clankemon-hook.exe"
  Delete "$INSTDIR\clankemon-hook.exe.old"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
  DeleteRegKey HKCU "${KEY}"
SectionEnd
