; Extra steps for the installer that Tauri generates.

; The person has just accepted terms.txt on the installer's license page.
!macro NSIS_HOOK_POSTINSTALL
  ExecWait '"$INSTDIR\${MAINBINARYNAME}.exe" --register --accept-terms'
!macroend

; Keep the registration when the uninstaller runs only to make way for a newer
; version.
!macro NSIS_HOOK_PREUNINSTALL
  ${If} $UpdateMode <> 1
    ExecWait '"$INSTDIR\${MAINBINARYNAME}.exe" --unregister'
  ${EndIf}
!macroend

; "Delete the application data" on the uninstaller also covers the history.
!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $DeleteAppDataCheckboxState = 1
  ${AndIf} $UpdateMode <> 1
    RMDir /r "$LOCALAPPDATA\LinkRouter"
  ${EndIf}
!macroend
