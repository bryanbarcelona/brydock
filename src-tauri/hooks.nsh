; Uninstalling BryDock takes its data with it. An update runs the uninstaller too,
; and must not.
!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $UpdateMode <> 1
    RMDir /r "$LOCALAPPDATA\BryGroup\BryDock"
    RMDir "$LOCALAPPDATA\BryGroup"
    RMDir /r "$LOCALAPPDATA\io.github.bryanbarcelona.brydock"
    RMDir /r "$APPDATA\io.github.bryanbarcelona.brydock"
  ${EndIf}
!macroend
