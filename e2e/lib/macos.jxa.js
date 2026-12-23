/* What the end-to-end test asks macOS itself (e2e/lib/system.mjs): is the window really on screen,
   what is really on the clipboard, what has Finder selected. It never asks Ithmo.

     osascript -l JavaScript e2e/lib/macos.jxa.js '{"do":"windows","pid":123}'

   GitHub's Macs let osascript drive other programs ("Accessibility"); a Mac of one's own asks. */
/* global Application, ObjC, $ */
ObjC.import('AppKit')

const program = (pid) => Application('System Events').processes.whose({ unixId: pid })[0]
const attribute = (w, name) => {
  try {
    return w.attributes.byName(name).value()
  } catch {
    return null
  }
}
const pasteboard = () => $.NSPasteboard.generalPasteboard
/** What a password manager puts beside a password: keep it out of histories */
const SECRET = 'org.nspasteboard.ConcealedType'

const can = {
  windows({ pid }) {
    const p = program(pid)
    return {
      front: p.frontmost(),
      windows: p.windows().map((w) => {
        const [[x, y], [width, height]] = [w.position(), w.size()]
        return { title: w.name(), kind: w.subrole(), minimised: attribute(w, 'AXMinimized'), full: attribute(w, 'AXFullScreen'), x, y, w: width, h: height }
      }),
    }
  },
  /** One of the window's own three buttons: AXCloseButton, AXMinimizeButton, AXFullScreenButton (AXZoomButton) */
  light({ pid, title, which }) {
    const w = program(pid).windows.whose({ name: title })[0]
    const button = w.buttons().find((b) => which.includes(b.subrole()))
    if (!button) throw new Error(`no such button: ${w.buttons().map((b) => b.subrole())}`)
    button.click()
    return {}
  },
  restore({ pid, title }) {
    program(pid).windows.whose({ name: title })[0].attributes.byName('AXMinimized').value = false
    return {}
  },
  'leave full screen'({ pid, title }) {
    program(pid).windows.whose({ name: title })[0].attributes.byName('AXFullScreen').value = false
    return {}
  },
  /** The menu bar's icon: opens its menu, and picks a line of it (`path`: one, or one with a line of
      its own menu) */
  tray({ pid, path }) {
    const p = program(pid)
    const item = p.menuBars().at(-1).menuBarItems[0]
    item.click()
    delay(0.4)
    let menu = item.menus[0]
    let names = []
    for (const [i, name] of path.entries()) {
      const lines = menu.menuItems()
      names = lines.map((l) => l.name())
      const line = lines[names.indexOf(name)]
      if (!line) {
        for (let n = 0; n <= i; n++) Application('System Events').keyCode(53)
        return { lines: names, picked: false }
      }
      line.click()
      delay(0.3)
      if (i < path.length - 1) menu = line.menus[0]
    }
    if (!path.length) {
      names = menu.menuItems().map((l) => l.name())
      Application('System Events').keyCode(53)
    }
    return { lines: names, picked: path.length > 0 }
  },
  clipboard() {
    const files = ObjC.deepUnwrap(pasteboard().propertyListForType('NSFilenamesPboardType'))
    const kinds = ObjC.deepUnwrap(pasteboard().pasteboardItems.valueForKey('types')) ?? []
    return { files: files ?? [], text: ObjC.unwrap(pasteboard().stringForType('public.utf8-plain-text')) ?? null, secret: kinds.flat().includes(SECRET) }
  },
  copy({ text, textOf, files, private: secret }) {
    void pasteboard().clearContents // (without brackets: that's how this bridge calls it)
    if (files) pasteboard().writeObjects($(files.map((f) => $.NSURL.fileURLWithPath(f))))
    else pasteboard().setStringForType(textOf ? $.NSString.stringWithContentsOfFileEncodingError(textOf, $.NSUTF8StringEncoding, null) : $(text), 'public.utf8-plain-text')
    if (secret) pasteboard().setStringForType($(''), SECRET)
    return {}
  },
  folders() {
    const finder = Application('Finder')
    const path = (item) => decodeURIComponent(item.url().replace(/^file:\/\//, '')).replace(/\/$/, '')
    return { folders: finder.finderWindows().map((w) => ({ path: path(w.target()), selected: [] })), selected: finder.selection().map(path) }
  },
  'close folders'() {
    Application('Finder').finderWindows().forEach((w) => w.close())
    return {}
  },
  /** An open or save panel: a window of its own, or a sheet */
  panels({ pid }) {
    const p = program(pid)
    return { panels: p.windows().flatMap((w) => [...(w.subrole() === 'AXDialog' ? [w.name()] : []), ...w.sheets().map(() => `a sheet of ${w.name()}`)]) }
  },
  escape() {
    Application('System Events').keyCode(53)
    return {}
  },
  /** Pressed wherever the keyboard is: what a global shortcut listens to */
  keys({ key, held }) {
    Application('System Events').keystroke(key, { using: held })
    return {}
  },
  programs() {
    return { names: Application('System Events').processes().map((p) => p.name()) }
  },
}

// osascript calls this with what stands after the file's name
// eslint-disable-next-line no-unused-vars
function run([ask]) {
  const { do: what, ...given } = JSON.parse(ask)
  return JSON.stringify(can[what](given))
}
