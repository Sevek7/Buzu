!macro BuzuRestoreTaskbarBeforeReplacingBinary
  !insertmacro CheckIfAppIsRunning "$INSTDIR\${MAINBINARYNAME}.exe" "${PRODUCTNAME}"
  ${If} ${FileExists} "$LOCALAPPDATA\${BUNDLEID}\taskbar-recovery"
    Push $R9
    StrCpy $R9 1
    ClearErrors
    ExecWait '"$INSTDIR\${MAINBINARYNAME}.exe" --buzu-restore-taskbar' $R9
    ${If} ${Errors}
    ${OrIf} $R9 != 0
      IfSilent buzu_taskbar_recovery_abort
      MessageBox MB_OK|MB_ICONEXCLAMATION "Buzu could not restore the Windows taskbar. Open Buzu, choose Restore Windows taskbar, then close it and try again."
      buzu_taskbar_recovery_abort:
      SetErrorLevel 1
      Abort
    ${EndIf}
    Pop $R9
  ${EndIf}
!macroend

!macro NSIS_HOOK_PREINSTALL
  !insertmacro BuzuRestoreTaskbarBeforeReplacingBinary
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  !insertmacro BuzuRestoreTaskbarBeforeReplacingBinary
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $UpdateMode <> 1
    Push $R8
    Push $R9
    ReadRegStr $R9 HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "${BUNDLEID}"
    StrCpy $R8 '"$INSTDIR\${MAINBINARYNAME}.exe"'
    ${If} $R9 == $R8
      DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "${BUNDLEID}"
    ${EndIf}
    Pop $R9
    Pop $R8
  ${EndIf}
!macroend
