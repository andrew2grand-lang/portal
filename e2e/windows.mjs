// What launch.mjs and install.mjs ask of a real Windows (Mission 11 §12.1): its processes, its firewall
// rules, who a file belongs to. PowerShell is fine here: this is a test tool on GitHub's computers and
// ships with nothing. (Ithmo itself starts none: scripts/old-parts.test.ts.)
import { execFileSync } from 'node:child_process'
import { readFileSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'

/** A PowerShell script's output. It stops at the first thing that goes wrong; that a last question found
    nothing isn't one (without the exit it would end with 1). */
export function ps(script) {
  const all = `$ErrorActionPreference = 'Stop'; $ProgressPreference = 'SilentlyContinue'; [Console]::OutputEncoding = [Text.Encoding]::UTF8; ${script}; exit 0`
  return execFileSync('powershell', ['-NoProfile', '-NonInteractive', '-EncodedCommand', Buffer.from(all, 'utf16le').toString('base64')], { encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'], timeout: 60_000 }).trim()
}
/** What a running copy writes about itself. (Windows, and so Ithmo, asks TMP before TEMP; Node the other
    way round, and Git's shell sets them apart.) */
export const markFile = () => join(process.env.TMP || tmpdir(), 'com.ithmo.desktop.alive')

/** Starts a program as somebody else who uses this computer. Its id. */
export function startAs(name, password, exe) {
  // The program would keep PowerShell's output open for as long as it runs: so the id comes in a file
  const said = join(tmpdir(), 'ithmo-started-as.txt')
  rmSync(said, { force: true })
  const script = `$ErrorActionPreference = 'Stop'; $c = New-Object Management.Automation.PSCredential(${quoted(name)}, (ConvertTo-SecureString ${quoted(password)} -AsPlainText -Force)); (Start-Process -FilePath ${quoted(exe)} -Credential $c -LoadUserProfile -WorkingDirectory 'C:\\' -PassThru).Id | Set-Content -LiteralPath ${quoted(said)}`
  execFileSync('powershell', ['-NoProfile', '-NonInteractive', '-EncodedCommand', Buffer.from(script, 'utf16le').toString('base64')], { stdio: 'ignore', timeout: 60_000 })
  return Number(readFileSync(said, 'utf8').trim())
}

const list = (script) => {
  const out = ps(`ConvertTo-Json -Compress -InputObject @(${script})`)
  return out ? JSON.parse(out) : []
}
const quoted = (s) => `'${s.replaceAll("'", "''")}'`

/** Ithmo's own data folder on this account: its WebView2 helpers name it on their command line */
export const webviewFolder = () => join(process.env.LOCALAPPDATA, 'com.ithmo.desktop')

/** The WebView2 helpers of this account's Ithmo; `browser`: the one that started the others; `type`: what
    one of those does ("renderer": the page) */
export function webviews() {
  return list(
    `Get-CimInstance Win32_Process -Filter "Name='msedgewebview2.exe'" | Where-Object { $_.CommandLine -like ${quoted(`*${webviewFolder()}*`)} } | ForEach-Object { @{ pid = $_.ProcessId; parent = $_.ParentProcessId; browser = ($_.CommandLine -notlike '*--type=*'); type = $(if ($_.CommandLine -match '--type=([a-z-]+)') { $Matches[1] }) } }`,
  )
}

/** Every thread of it stops, as a process that hangs: it can't end by itself any more */
export function freeze(pid) {
  ps(
    `$p = Get-Process -Id ${pid}; Add-Type -MemberDefinition '[DllImport("ntdll.dll")] public static extern int NtSuspendProcess(IntPtr h);' -Name Nt -Namespace W; [void][W.Nt]::NtSuspendProcess($p.Handle)`,
  )
}

/** The firewall's rules for a program, as Windows says them */
export function rulesFor(exe) {
  return list(
    `(New-Object -ComObject HNetCfg.FwPolicy2).Rules | Where-Object { $_.ApplicationName -eq ${quoted(exe)} } | ForEach-Object { @{ name = $_.Name; description = $_.Description; protocol = $_.Protocol; inbound = ($_.Direction -eq 1); allow = ($_.Action -eq 1); profiles = $_.Profiles; enabled = $_.Enabled } }`,
  )
}
export function addRule(exe, name, action) {
  ps(`New-NetFirewallRule -DisplayName ${quoted(name)} -Direction Inbound -Action ${action} -Program ${quoted(exe)} -Profile Any | Out-Null`)
}
export function removeRules(exe) {
  ps(`Get-NetFirewallApplicationFilter -Program ${quoted(exe)} -ErrorAction SilentlyContinue | Get-NetFirewallRule | Remove-NetFirewallRule`)
}

/** What's wrong with Ithmo's rules, or '' when they are what the installer promises: files over TCP,
    finding the other computer over UDP, on every kind of network, and nothing that blocks */
export function rulesWrong(rules, name = 'Ithmo') {
  const inbound = rules.filter((r) => r.inbound)
  const wrong = []
  if (inbound.some((r) => !r.allow)) wrong.push('one still blocks')
  if (inbound.length !== 2) wrong.push(`${inbound.length} rules instead of 2`)
  for (const [protocol, what] of [[6, 'TCP'], [17, 'UDP']]) {
    const r = inbound.find((x) => x.protocol === protocol)
    if (!r) wrong.push(`none for ${what}`)
    else if (r.name !== name || !r.enabled || (r.profiles & 7) !== 7 || !r.description?.startsWith(`${name}: `)) wrong.push(`${what}: ${JSON.stringify(r)}`)
  }
  return wrong.join('; ')
}
