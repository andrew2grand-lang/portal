; Ithmo NSIS installer hooks (per-machine install, elevated).
; Program-based firewall rules so Windows never shows its first-run prompt
; (pressing Cancel there creates Block rules that silently win forever).
; Covers TCP and UDP (incl. mDNS on 5353) on Domain, Private and Public:
; plenty of home networks end up marked Public, and the app must work there.
; Rule names come from the product name (PRODUCTNAME, from tauri.conf.json).
;
; Mission 07 §4.4.3: "Send with Ithmo" on files and folders in File Explorer,
; per user (HKCU, the account that installs). Explorer runs the verb once per
; selected item (MultiSelectModel Player lifts its 15-item limit); the app
; gathers them into one list. On Windows 11 it's under "Show more options":
; the top-level menu needs a packaged app identity (the Store, later).
; The uninstaller removes the verbs and the "Open at login" value.

!macro ITHMO_WRITE_VERB KEY
  WriteRegStr HKCU "${KEY}" "" "Send with ${PRODUCTNAME}"
  WriteRegStr HKCU "${KEY}" "Icon" "$INSTDIR\${MAINBINARYNAME}.exe,0"
  WriteRegStr HKCU "${KEY}" "MultiSelectModel" "Player"
  WriteRegStr HKCU "${KEY}\command" "" '"$INSTDIR\${MAINBINARYNAME}.exe" --send "%1"'
!macroend

; A copy of Ithmo that runs is closed by the installer's own next step, through
; Windows' Restart Manager (CheckIfAppIsRunning in Tauri's template): one that's
; well ends in good order, whoever's it is. But one that hangs (Mission 10 §1.0:
; it must not stand in the way, and the PC must come back without a restart)
; would be waited for half a minute there. So it's asked first: does the thread
; of its window answer within 3 s? The window is the hand-over's own
; (tauri-plugin-single-instance; src-tauri/src/instance.rs asks the same one).
; If it doesn't, every Ithmo.exe is ended, by its own name and nothing else's.
;
; Its WebView2 helpers are left alone. They hold no file of the installer's; since
; 0.6.0-beta.5 they end with Ithmo, and what an older one left behind is cleared
; by the new Ithmo's first start (Mission 11 §12.1).
;
; No other program is started for any of this: no PowerShell, taskkill or netsh.
; In an unsigned installer they are what virus scanners look for.
!macro ITHMO_END_ONE_THAT_HANGS
  FindWindow $0 "${BUNDLEID}-sic" "${BUNDLEID}-siw"
  ${If} $0 <> 0
    ClearErrors
    SendMessage $0 0 0 0 $1 /TIMEOUT=3000 ; WM_NULL: does nothing but come back
    ${If} ${Errors}
      DetailPrint "${PRODUCTNAME} doesn't answer: ending it"
      nsis_tauri_utils::KillProcess "${MAINBINARYNAME}.exe"
      Pop $0
      Sleep 800
    ${EndIf}
  ${EndIf}
!macroend

; Ithmo writes its own firewall rules, and takes them away: the same code as "Fix
; it" in the app (crates/portal-sys/src/firewall.rs). If that fails, Windows asks
; at the first start, and "Fix it" is there.
!macro ITHMO_FIREWALL ARGUMENT
  nsExec::ExecToLog /TIMEOUT=20000 '"$INSTDIR\${MAINBINARYNAME}.exe" ${ARGUMENT}'
  Pop $0
  DetailPrint "Windows Firewall: $0"
!macroend

!macro NSIS_HOOK_PREINSTALL
  !insertmacro ITHMO_END_ONE_THAT_HANGS
!macroend

!macro NSIS_HOOK_POSTINSTALL
  !insertmacro ITHMO_FIREWALL "--allow-in-firewall"
  !insertmacro ITHMO_WRITE_VERB "Software\Classes\*\shell\${PRODUCTNAME}"
  !insertmacro ITHMO_WRITE_VERB "Software\Classes\Directory\shell\${PRODUCTNAME}"
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  !insertmacro ITHMO_END_ONE_THAT_HANGS
  !insertmacro ITHMO_FIREWALL "--forget-in-firewall"
  DeleteRegKey HKCU "Software\Classes\*\shell\${PRODUCTNAME}"
  DeleteRegKey HKCU "Software\Classes\Directory\shell\${PRODUCTNAME}"
  ; "Open at login" (tauri-plugin-autostart writes this value under the app's name)
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "${PRODUCTNAME}"
!macroend
