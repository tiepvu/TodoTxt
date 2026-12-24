; Trägt den Installationsordner in den PATH des Benutzers ein, damit `todo` im Terminal
; startet, und entfernt ihn beim Deinstallieren. PowerShell statt NSIS-Befehlen, weil NSIS
; Texte ab 1024 Zeichen abschneidet und damit einen langen PATH beschädigen würde.
!define TODO_HOOKS "${__FILEDIR__}"

!macro TODO_PATH ACTION
  InitPluginsDir
  File "/oname=$PLUGINSDIR\path.ps1" "${TODO_HOOKS}\path.ps1"
  nsExec::ExecToLog 'powershell.exe -NoProfile -NonInteractive -ExecutionPolicy Bypass -File "$PLUGINSDIR\path.ps1" ${ACTION} "$INSTDIR"'
  Pop $0
  ${If} $0 != 0
    DetailPrint "PATH konnte nicht angepasst werden ($0)"
  ${EndIf}
!macroend

!macro NSIS_HOOK_POSTINSTALL
  !insertmacro TODO_PATH add
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  !insertmacro TODO_PATH remove
!macroend
