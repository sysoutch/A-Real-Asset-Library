; Makes sure that an update replaces the program, or says that it did not.
;
; If the program could not be written, the installer used to skip it: nobody
; answers its question in a silent installation, and "Ignore" was the answer then.
; The old program stayed, but the new version was registered.

; Without "Ignore", the installation stops if a file cannot be written.
AllowSkipFiles off

; For how long to wait for the program: 80 times 250 ms are 20 seconds.
!define PROGRAM_TRIES 80
!define PROGRAM_PAUSE 250

!macro NSIS_HOOK_PREINSTALL
  ; Tauri does this after the hook, too. Waiting makes only sense when the app is closed.
  !insertmacro CheckIfAppIsRunning "$INSTDIR\${MAINBINARYNAME}.exe" "${PRODUCTNAME}"

  ; Something else can hold the program for a moment, such as a virus scanner.
  ; Opening it to append changes nothing in it. Nothing is installed yet here, so
  ; the old version stays complete if this is where it ends.
  ${If} ${FileExists} "$INSTDIR\${MAINBINARYNAME}.exe"
    program_wait:
    StrCpy $1 0
    ${Do}
      ClearErrors
      FileOpen $0 "$INSTDIR\${MAINBINARYNAME}.exe" a
      ${IfNot} ${Errors}
        FileClose $0
        ${ExitDo}
      ${EndIf}
      ${If} $1 = 0
        DetailPrint "Waiting until ${MAINBINARYNAME}.exe can be replaced"
      ${EndIf}
      IntOp $1 $1 + 1
      ${If} $1 >= ${PROGRAM_TRIES}
        MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "${PRODUCTNAME} cannot be replaced. Another program may be using it:$\n$\n$INSTDIR\${MAINBINARYNAME}.exe$\n$\nClose that program or wait a moment, then try again." /SD IDCANCEL IDRETRY program_wait
        ${If} ${Silent}
          !insertmacro WriteErrorToConsole "${PRODUCTNAME} was not installed. Another program may be using $INSTDIR\${MAINBINARYNAME}.exe.$\n"
        ${EndIf}
        Abort "${PRODUCTNAME} was not installed. The version you had is still there."
      ${EndIf}
      Sleep ${PROGRAM_PAUSE}
    ${Loop}
    ClearErrors
  ${EndIf}
!macroend
