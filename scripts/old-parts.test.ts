// Mission 11 §1.6: parts that were replaced stay gone. The owner chose a Wi-Fi symbol of our own, and
// met the old one again in Help a mission later: nothing had looked. Fails when one of them is found
// in anything that ships: the window's source, the Rust crates' source, the Tauri and installer configs.
//
// What a later part of this mission still takes out is on the list NOT_YET with its section. An entry
// that's no longer found fails too, so the list empties as the work is done and none is forgotten.
import { readdirSync, readFileSync, statSync } from 'node:fs'
import { join } from 'node:path'
import { describe, expect, it } from 'vitest'

const root = join(import.meta.dirname, '..')

/** Folders and files that ship (or configure what ships), and among them the window's own */
const WINDOW = ['src']
const RUST = ['crates/portal-core/src', 'crates/portal-sys/src', 'crates/portal-scan/src', 'src-tauri/src']
const SHIPPED = [
  ...WINDOW,
  ...RUST,
  'public',
  'index.html',
  'package.json',
  'crates/portal-core/build.rs',
  'crates/portal-core/Cargo.toml',
  'crates/portal-sys/Cargo.toml',
  'crates/portal-scan/build.rs',
  'crates/portal-scan/Cargo.toml',
  'src-tauri/build.rs',
  'src-tauri/Cargo.toml',
  'src-tauri/tauri.conf.json',
  'src-tauri/tauri.macos.conf.json',
  'src-tauri/tauri.windows.conf.json',
  'src-tauri/Info.plist',
  'src-tauri/capabilities',
  'src-tauri/windows',
]

/** Never scanned: the old look, kept unchanged on purpose (CLAUDE.md) */
const FROZEN = ['src/styles/legacy']

interface Part {
  part: string
  why: string
  in: string[]
  /** Finds it in a line */
  finds: RegExp
  /** Lines it must find, so that a rule with nothing left to find is still known to work … */
  like: string[]
  /** … and lines it must leave alone */
  unlike: string[]
}

const PARTS: Part[] = [
  {
    part: 'the icon set’s Wi-Fi symbol',
    why: 'ours is components/WifiIcon: two arcs and a dot, the one the owner chose',
    in: WINDOW,
    finds: /\bWifi(?:High|Low|Medium|None|Slash|X)(?:Icon)?\b/,
    like: ["import { WifiHighIcon } from '@phosphor-icons/react'", '<WifiSlash size={16} />', 'Icons.WifiXIcon'],
    unlike: ["import { WifiIcon } from '../../components/WifiIcon/WifiIcon'", '<WifiIcon size={16} weight="regular" />'],
  },
  {
    part: 'Try now',
    why: 'the link in the line of words, and its press began the search all over again (Mission 11 §2.8); the key the owner asked for says “Try again now”, and Ithmo goes on trying by itself just the same (Mission 12 §5)',
    in: SHIPPED,
    finds: /(?<![a-z])(?:re)?try now(?!here)/i,
    like: ['<Key>Try now</Key>', '<Key>Retry now</Key>'],
    unlike: ['// whatever is tried now goes silent in a moment', '// each entry now has a line of its own', '<Key>Try again now</Key>', "dispatch({ type: 'tryNow', id: x.peer })"],
  },
  {
    part: 'one word for every computer that isn’t there',
    why: 'it said “Asleep or off” of one that was awake on another network: “this is not good because it’s not true”. Now only what Ithmo knows (Mission 12 §12, window/deviceWords.ts)',
    in: SHIPPED,
    finds: /asleep or off|still looking for/i,
    like: ["word: 'Asleep or off',", '`${name} looks asleep or off. Wake it and open Ithmo on it.`', 'line: `Still looking for ${name}. Is it awake?`'],
    unlike: ["'It may be off, asleep or on another Wi-Fi.',", 'sub={`Keep ${APP_NAME} open on the other one`}'],
  },
  {
    part: '“on the same Wi-Fi”',
    why: 'any network will do, as long as both computers are on it: a hotspot, a friend’s Wi-Fi, a cable (Mission 12 §14)',
    in: SHIPPED,
    finds: /same Wi-?Fi|same home network/i,
    like: ["'Are both on the same Wi-Fi?'", "fix: 'Put both on the same home network: its Wi-Fi, or plugged into its router.',"],
    unlike: ["'Are both on the same network (Wi-Fi, a hotspot or a cable)?'"],
  },
  {
    part: 'the pop-up in light',
    why: 'it’s always dark, whatever Ithmo or the computer is set to (the owner’s decision, Mission 12 item 38)',
    in: ['src/window/Popup.tsx', 'src/window/popupLogic.ts', 'src/core/popup.ts', 'src-tauri/src'],
    finds: /\beffective_dark\b|\bdark(?:\?)?: (?:Option<bool>|boolean \| null)/,
    like: ['pub fn effective_dark(_app: &AppHandle) -> Option<bool> {', '        dark: Option<bool>,', '  dark: boolean | null'],
    unlike: ['// near-black, in dark too', 'const dark = matchMedia()'],
  },
  {
    part: 'Send something else',
    why: 'files added during a send join it, from one row that’s always in the same place (§3.2)',
    in: SHIPPED,
    finds: /send something else/i,
    like: ['<span>Send something else: drop it here, or</span>'],
    unlike: ['a link or something else that isn’t sent'],
  },
  {
    part: 'the Shelf’s edit card',
    why: 'a kept item opens on the page it can be written on, as large as the Shelf’s card, not in four lines among the rows (§6)',
    in: WINDOW,
    finds: /\bShelfEditCard\b|\.shelfEdit(?:Text|Foot|Where|Remove)?(?:\s*[{,:}]|$)|Edit on the Shelf/,
    like: ['function ShelfEditCard({ item, onClose, onRemove }: {', '.shelfEditText:focus-visible {', '<div className={s.shelfEditFoot}>', '<li ref={card} className={s.shelfEdit} role="group" aria-label="Edit on the Shelf">'],
    unlike: ["if (item) dispatch({ type: 'shelfEdit', id: item.id, ...note, answered })", 'core.shelfEdit(a.id, null, a.text, a.private).then(', 'shelfEdit: (id: ShelfId, name: string | null, text: string | null) =>'],
  },
  {
    part: '“Ask me” for more than 50 at once, and the question about it in the pop-up',
    why: 'they’re in one folder by themselves, and Received has the way back (Mission 12 item 15)',
    in: SHIPPED,
    finds: /\bMany::Ask\b|\bmany(?:\?)?: 'ask'|label: 'Ask me'|Keep them together in one folder|\bLeaveThem\b|'leave_them'/,
    like: ['many: Many::Ask,', "  many: 'ask' | 'folder' | 'loose'", "  { value: 'ask', label: 'Ask me' },", 'line: "Keep them together in one folder?"', 'Does::LeaveThem => "Leave them",', "key('leave_them')"],
    unlike: ['Incoming::Ask', "incoming: 'ask',", 'Some(Asks::Many)', "title: 'Leave them loose'", "title: 'Keep them together'"],
  },
  {
    part: 'a made-up file in the path that files go to',
    why: 'the path stands there once, as the folder only (“I know is just an example but it’s very alarming”, Mission 12 item 16)',
    in: ['src/window', 'src/engine'],
    finds: /photo\.jpg|\bThey go to\b/,
    like: ['`Straight into the folder: ${folder}${sep}photo.jpg`', '<span>They go to </span>'],
    unlike: ['<span>Files go to </span>', 'Harbour at dusk.jpg'],
  },
  {
    part: 'the question on the Shelf’s page',
    why: 'the page is small again with one key, and nothing is lost or asked: a change that isn’t saved waits, and its row says so (Mission 12, item 26)',
    in: WINDOW,
    finds: /Leave without saving|\bKeep editing\b/,
    like: ['                Leave without saving?', '              Keep editing'],
    unlike: ['Leave them loose', '// it keeps the editing going'],
  },
  {
    part: 'Undo after History’s Clear all',
    why: 'Clear all asks with a second press, as the Shelf’s Remove does, and then it’s done (Mission 12, item 41)',
    in: SHIPPED,
    finds: /history_?undo/i,
    like: ["| { type: 'historyUndo' }", "historyUndo: () => invoke<void>('portal_history_undo'),", 'Cmd::HistoryUndo(reply) => {', '{world.historyUndoUntil && ('],
    unlike: ['Cmd::HistoryRemove(ids) => {', "case 'undoChange':"],
  },
  {
    part: 'a message in the window’s foot',
    why: 'every message stands in one place, over the lower part of the card; between Details and the arrow nobody looks (Mission 12, item 33)',
    in: WINDOW,
    finds: /\bsaidInNote\b|\bGoodNews\b|\bdata-message=\{said/,
    like: ["| { type: 'saidInNote' }", '<GoodNews said={said} />', '<p ref={line} className={s.messageText} data-message={said.text}>'],
    unlike: ['export const saidNote = ({ text, more }: Said): NoteWords => ({', '<div key={name} className={s.pair} data-message={name}>'],
  },
  {
    part: 'powershell.exe',
    why: 'a hidden PowerShell started by a program without a signature is what antivirus looks for: ask Windows itself (§12.1)',
    in: SHIPPED,
    finds: /\b(?:powershell|pwsh)\.exe|Command::new\(\s*"(?:powershell|pwsh)\b/i,
    like: ['let mut cmd = std::process::Command::new("powershell.exe");', 'Command::new("powershell")', 'nsExec::ExecToLog `PowerShell.exe -NoProfile`'],
    unlike: ['("powershell", TargetOs::Macos, "Call the program directly, or ship a shell script version."),'],
  },
  {
    part: 'a system tool started for something a call can do',
    why: 'antivirus looks for these too, each start takes time, and Windows and macOS answer the same questions themselves (§12.1)',
    in: SHIPPED,
    finds: /\b(?:Command::new|Exec\w*)\b[^\n]*?["'`/\\](?:taskkill|netsh|wmic|cmd|scutil|sw_vers|osascript)\b/i,
    like: [
      "nsExec::ExecToLog /TIMEOUT=15000 'taskkill /F /T /IM \"${MAINBINARYNAME}.exe\"'",
      "nsExec::ExecToLog 'netsh advfirewall firewall delete rule name=\"${PRODUCTNAME}\"'",
      `ExecWait '"$SYSDIR\\cmd.exe" /c del'`,
      'Command::new("wmic").arg("process")',
      'std::process::Command::new("/usr/sbin/scutil").args(["--get", "ComputerName"])',
      'let out = std::process::Command::new("/usr/bin/sw_vers").arg(flag).output().ok()?;',
      'Command::new("osascript")',
    ],
    unlike: ['("taskkill", TargetOs::Macos, "Use psutil or Popen.terminate()."),', 'nsExec::ExecToLog \'"$INSTDIR\\${MAINBINARYNAME}.exe" --allow-in-firewall\'', 'for cmd in commands { let child = Command::new(cmd)'],
  },
  {
    part: 'a program that’s started',
    why: 'every one Ithmo starts is on the list ALLOWED, with its reason: a new one is a decision (§12.1)',
    in: SHIPPED,
    finds: /\bCommand::new\(|\b(?:nsExec::\w+|ExecWait|ExecShell(?:Wait)?|Exec)\s|\bShellExecute(?:Ex)?[AW]?\(|\bCreateProcess\w*\(/,
    like: ['let child = Command::new(cmd)', 'nsExec::ExecToLog /TIMEOUT=20000', "ExecWait '$R1'", 'ShellExecuteExW(&mut how)', 'CreateProcessW(None, None)'],
    unlike: ['use std::process::Command;', '// (it executes nothing)'],
  },
  {
    part: 'a list of the computer’s processes',
    why: 'one look, on Windows, after a run that didn’t end cleanly, for WebView2 helpers it left behind (the owner’s decision): what else runs here is none of Ithmo’s business',
    in: RUST,
    finds: /\bCreateToolhelp32Snapshot\(|\b(?:K32)?EnumProcesses\b|\bNtQuerySystemInformation\b|\bWTSEnumerateProcesses\w*|\bproc_list\w*pids\b|\bKERN_PROC_ALL\b/,
    like: ['let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0)', 'K32EnumProcesses(&mut ids)', 'WTSEnumerateProcessesExW(None)', 'libc::proc_listallpids(ptr, len)'],
    unlike: ['CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW,', 'libc::proc_pidpath(pid as i32, buf)'],
  },
  {
    part: 'a search of the whole network',
    why: 'only the planner starts one, and only while a person is looking for computers to pair: anywhere else it looks like an attack, and routers answer it by ignoring this computer (§2.3)',
    in: RUST,
    finds: /(?:\.|::)(?:maybe_)?sweep\(|\b(?:Cmd|Out)::Sweep\b/,
    like: ['d.sweep();', 'Discovery::sweep(&d);', 'self.maybe_sweep(now);', 'out.push(Out::Sweep);', 'self.send(Cmd::Sweep);'],
    unlike: ['d.stop_sweep(),', 'out.push(Out::StopSweep);', 'self.sent.sweeps += 1;'],
  },
  {
    part: 'a system notification',
    why: 'everything Ithmo says outside its window is in its own pop-up (§7.1); with them go their two crates, the npm package and the permission',
    in: SHIPPED,
    finds: /\bnotify::show\(|\btauri[-_](?:plugin|winrt)[-_]notification\b|@tauri-apps\/plugin-notification|"notification:|\b(?:UN|NS)UserNotification/,
    like: ['crate::notify::show(&app2, &title, &body);', '.plugin(tauri_plugin_notification::init());', 'tauri-winrt-notification = "=0.8.1"', '"notification:default",', '"@tauri-apps/plugin-notification": "2.5.1",', 'UNUserNotificationCenter::currentNotificationCenter()'],
    unlike: ['//! Never a standard Mac or Windows notification', 'use objc2_app_kit::NSApplicationDidBecomeActiveNotification;'],
  },
  {
    part: 'the corner note',
    why: 'what Ithmo says outside its window is in its pop-up, low in the middle of the screen (§7.1): the old one was a square box in a corner that nobody could press',
    in: WINDOW,
    finds: /\bview=overlay\b|(['"])overlay\1|\bOverlay\b|\boverlayWords\b/,
    like: ["import { Overlay } from './window/Overlay'", "if (new URLSearchParams(location.search).get('view') === 'overlay') {", '<Overlay />', 'open(`${base}?view=overlay&theme=dark`)'],
    unlike: ['the OS draws the real traffic lights over this bar (overlay title bar).', 'a layer over the drop area: an overlay slot'],
  },
  {
    part: 'a question about the desktop',
    why: 'which windows are there, is the screen locked, how long has nobody touched it, does something keep the display on: Ithmo never asks the system any of it, and neither does a test (the owner’s decision, DECISIONS 657)',
    in: [...RUST, 'e2e', '.github'],
    finds: /\bCG(?:WindowList|Session)Copy\w*|\bCGEventSource\w*SinceLast\w*|\bIOPMCopyAssertion\w*|\bGetLastInputInfo\b|\bSHQueryUserNotificationState\b|\bOpenInputDesktop\b|\bWTS(?:Register|Query)Session\w*|\bEnum(?:Desktop|Child|Thread)?Windows\b|\bSCShareableContent\b|ScreenIsLocked/,
    like: ['CGWindowListCopyWindowInfo(1 | 16, 0)', 'CGSessionCopyCurrentDictionary()', 'CGEventSourceSecondsSinceLastEventType(0, u32::MAX)', 'IOPMCopyAssertionsStatus(&mut status)', 'GetLastInputInfo(&mut last)', 'SHQueryUserNotificationState()', 'OpenInputDesktop(DESKTOP_CONTROL_FLAGS(0), false, DESKTOP_SWITCHDESKTOP)', 'EnumWindows(Some(each), LPARAM(0))'],
    unlike: ['FindWindowExW(None, after, class, PCWSTR::null())', 'IOPMAssertionCreateWithName(kind, level, name, &mut id)', 'NSEvent::mouseLocation()'],
  },
  {
    part: 'a window shown past the framework',
    why: 'the framework doesn’t hear of it and still thinks the window is hidden: then × does nothing and − makes it vanish (§12.4)',
    in: RUST,
    finds: /\bShowWindow(?:Async)?\s*\(|\|\s*SWP_(?:SHOW|HIDE)WINDOW\b|\bSWP_(?:SHOW|HIDE)WINDOW\s*[|)]/,
    like: ['let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);', 'ShowWindowAsync(hwnd, SW_HIDE);', 'SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW);', 'SetWindowPos(hwnd, None, 0, 0, 0, 0, SWP_SHOWWINDOW);'],
    unlike: ['let _ = window.show();', 'HWND_TOP, SWP_NOSIZE, SWP_SHOWWINDOW, SetWindowPos, ShowWindow,'],
  },
]

/** [part, file, text on the line, why there]: the only places one may stay */
const ALLOWED: [string, string, string, string][] = [
  // The one planner decides, and its own tests hold when: only while a person looks, once
  ['a search of the whole network', 'crates/portal-core/src/node/effort.rs', 'out.push(Out::Sweep);', 'decides'],
  ['a search of the whole network', 'crates/portal-core/src/node/trust.rs', '(Out::Sweep, Some(d)) => {', 'does what the planner says'],
  ['a search of the whole network', 'crates/portal-core/src/node/trust.rs', 'd.sweep();', 'does what the planner says'],
  ['a search of the whole network', 'crates/portal-core/src/net/discovery.rs', 'self.send(Cmd::Sweep);', 'sends it'],
  ['a search of the whole network', 'crates/portal-core/src/net/discovery.rs', '(Cmd::Sweep, Some(_), _) if', 'sends it'],
  // What Ithmo starts: itself, and nothing else
  ['a program that’s started', 'src-tauri/src/instance.rs', 'std::process::Command::new(exe).args(std::env::args_os().skip(1)).env(RELAUNCHED, "1").spawn()', 'this launch again, once the copy it was waiting on has turned out to hang'],
  ['a program that’s started', 'crates/portal-sys/src/firewall.rs', 'ShellExecuteExW(&mut how)', '“Fix it” for the firewall: Ithmo itself as an administrator, which only Windows can start'],
  ['a program that’s started', 'src-tauri/windows/hooks.nsh', '"$INSTDIR\\${MAINBINARYNAME}.exe" ${ARGUMENT}', 'the installer and the uninstaller: Ithmo writes its own firewall rules, and takes them away'],
  // (The scanner is a tool of its own; the app doesn't have it)
  ['a program that’s started', 'crates/portal-scan/src/snapshot.rs', 'let child = Command::new(cmd)', 'asks a compiler for its version'],
  ['a list of the computer’s processes', 'crates/portal-sys/src/process.rs', 'CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0)', 'the one look'],
  // Only for one that's shown already and minimised: it comes back without taking the keyboard. A
  // hidden one is shown by the framework, in one place (src-tauri/src/window.rs)
  ['a window shown past the framework', 'crates/portal-sys/src/windows.rs', 'let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);', 'brings back a minimised one'],
  // The pop-up's own window (§7.1): the framework can only show one together with the keyboard, and
  // never asks or says whether this one is there. It has no buttons and nobody else shows or hides it
  ['a window shown past the framework', 'crates/portal-sys/src/quiet_window.rs', 'ShowWindow(HWND(window as *mut c_void), SW_SHOWNOACTIVATE)', 'the pop-up comes'],
  ['a window shown past the framework', 'crates/portal-sys/src/quiet_window.rs', 'ShowWindow(HWND(window as *mut c_void), SW_HIDE)', 'the pop-up goes'],
]

/** [the section that takes it out, part, file, text on the line] */
const NOT_YET: [string, string, string, string][] = [
]

const TEXT = /\.(ts|tsx|js|mjs|css|html|json|rs|toml|plist|nsh|svg|swift|ps1|yml)$/

/** Every text file under a path of the repo that ships: a test doesn't */
function files(path: string): string[] {
  const abs = join(root, path)
  if (FROZEN.some((f) => path === f || path.startsWith(`${f}/`))) return []
  if (statSync(abs).isDirectory()) return readdirSync(abs).flatMap((n) => files(join(path, n)))
  return TEXT.test(path) && !/\.test\.tsx?$/.test(path) ? [path] : []
}

/** A file's lines, those of a Rust test module left empty */
function lines(file: string): string[] {
  const text = readFileSync(join(root, file), 'utf8')
  const shipped = file.endsWith('.rs') ? text.replace(/^#\[cfg\(test\)\]\n(?:#\[[^\n]*\]\n)*mod \w+ \{[\s\S]*?^\}$/gm, (m) => m.replace(/[^\n]/g, '')) : text
  return shipped.split('\n')
}

const FOUND = PARTS.flatMap(({ part, in: places, finds }) =>
  places.flatMap(files).flatMap((file) => lines(file).flatMap((text, i) => (finds.test(text) ? [{ part, file, line: i + 1, text: text.trim() }] : []))),
)
const is = (f: (typeof FOUND)[number], part: string, file: string, text: string) => f.part === part && f.file === file && f.text.includes(text)

describe('parts that were replaced', () => {
  it.each(PARTS)('$part: gone from what ships, but for the lines on the two lists', ({ part, why }) => {
    const left = FOUND.filter((f) => f.part === part)
      .filter((f) => !ALLOWED.some(([p, file, text]) => is(f, p, file, text)) && !NOT_YET.some(([, p, file, text]) => is(f, p, file, text)))
      .map((f) => `${f.file}:${f.line}: ${f.text}`)
    expect(left, why).toEqual([])
  })

  it.each([...new Set(NOT_YET.map(([section]) => section))])('%s: what it still has to take out is all there (is it done? take the line off NOT_YET)', (done) => {
    const gone = NOT_YET.filter(([section, part, file, text]) => section === done && !FOUND.some((f) => is(f, part, file, text))).map(([, part, file, text]) => `${part}, ${file}: ${text}`)
    expect(gone, 'no longer there: take it off the list NOT_YET').toEqual([])
  })

  it('the places where one may stay are still there', () => {
    expect(ALLOWED.filter(([part, file, text]) => !FOUND.some((f) => is(f, part, file, text)))).toEqual([])
  })

  it('an entry on either list stands for one line: a second one like it, in the same file, is new', () => {
    const entries = [...ALLOWED.map(([part, file, text]) => [part, file, text]), ...NOT_YET.map(([, part, file, text]) => [part, file, text])]
    expect(entries.filter(([part, file, text]) => FOUND.filter((f) => is(f, part, file, text)).length > 1)).toEqual([])
  })

  it.each(PARTS)('$part: the rule finds it, and nothing that only looks like it', ({ finds, like, unlike }) => {
    expect(like.filter((l) => !finds.test(l))).toEqual([])
    expect(unlike.filter((l) => finds.test(l))).toEqual([])
  })
})
