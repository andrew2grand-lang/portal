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

!macro NSIS_HOOK_POSTINSTALL
  nsExec::ExecToLog 'netsh advfirewall firewall delete rule name="${PRODUCTNAME}" program="$INSTDIR\${MAINBINARYNAME}.exe"'
  nsExec::ExecToLog 'netsh advfirewall firewall add rule name="${PRODUCTNAME}" description="${PRODUCTNAME}: receive files from your other computer" dir=in action=allow program="$INSTDIR\${MAINBINARYNAME}.exe" enable=yes profile=domain,private,public protocol=TCP'
  nsExec::ExecToLog 'netsh advfirewall firewall add rule name="${PRODUCTNAME}" description="${PRODUCTNAME}: find your other computer (mDNS and broadcast)" dir=in action=allow program="$INSTDIR\${MAINBINARYNAME}.exe" enable=yes profile=domain,private,public protocol=UDP'
  !insertmacro ITHMO_WRITE_VERB "Software\Classes\*\shell\${PRODUCTNAME}"
  !insertmacro ITHMO_WRITE_VERB "Software\Classes\Directory\shell\${PRODUCTNAME}"
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  nsExec::ExecToLog 'netsh advfirewall firewall delete rule name="${PRODUCTNAME}" program="$INSTDIR\${MAINBINARYNAME}.exe"'
  DeleteRegKey HKCU "Software\Classes\*\shell\${PRODUCTNAME}"
  DeleteRegKey HKCU "Software\Classes\Directory\shell\${PRODUCTNAME}"
  ; "Open at login" (tauri-plugin-autostart writes this value under the app's name)
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "${PRODUCTNAME}"
!macroend
