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

; Mission 10 §1.0: a copy of Ithmo that stopped answering (a frozen window, a
; process left behind after End task) must not stand in the way of installing
; over it, and the owner's PC must come back without a restart. Before any file
; is written:
;  1. Ithmo.exe and the processes it started (taskkill /T: its WebView2 helpers
;     are its children), by Ithmo's own program name only;
;  2. WebView2 helpers left behind with no parent, only those whose command line
;     holds Ithmo's own data folder (its bundle id). Never msedgewebview2.exe in
;     general: Teams, Widgets and other apps use it too.
; ($$ is NSIS for a literal $.)
!macro NSIS_HOOK_PREINSTALL
  nsExec::ExecToLog /TIMEOUT=15000 'taskkill /F /T /IM "${MAINBINARYNAME}.exe"'
  nsExec::ExecToLog /TIMEOUT=15000 `powershell.exe -NoProfile -NonInteractive -ExecutionPolicy Bypass -Command "Get-CimInstance Win32_Process -Filter \"Name='msedgewebview2.exe'\" | Where-Object { $$_.CommandLine -like '*${BUNDLEID}*' } | ForEach-Object { Stop-Process -Id $$_.ProcessId -Force -ErrorAction SilentlyContinue }"`
  Sleep 800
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
