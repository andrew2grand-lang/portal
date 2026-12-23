/* What the end-to-end test asks macOS itself (e2e/lib/system.mjs): is the window really on screen,
   what is really on the clipboard, what has Finder selected. It never asks Ithmo.

     osascript -l JavaScript e2e/lib/macos.jxa.js '{"do":"windows","pid":123}'

   GitHub's Macs let osascript drive other programs ("Accessibility"); a Mac of one's own asks. */
/* global Application, ObjC, $ */
ObjC.import('AppKit')
ObjC.import('CoreGraphics')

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

/** Whose window lies above Ithmo's, if somebody's does: everything on screen from the front to the
    back, without the menu bar, the Dock and what else floats */
const above = (pid) => {
  const all = ObjC.deepUnwrap(ObjC.castRefToObject($.CGWindowListCopyWindowInfo(1 | 16, 0))).filter((w) => w.kCGWindowLayer === 0 && w.kCGWindowBounds.Width > 100)
  const own = all.findIndex((w) => w.kCGWindowOwnerPID === pid)
  return own > 0 ? all[0].kCGWindowOwnerName : null
}

/** A real click there, as with the mouse */
const click = (x, y) => {
  const [moved, down, up] = [5, 1, 2]
  for (const kind of [moved, down, up]) {
    $.CGEventPost($.kCGHIDEventTap, $.CGEventCreateMouseEvent(null, kind, $.CGPointMake(x, y), $.kCGMouseButtonLeft))
    delay(0.05)
  }
}
/** This button of a dialog, which has it in a group of its own or not */
const button = (part, name, deep = 3) => {
  const it = part.buttons().find((b) => b.name() === name)
  if (it || !deep) return it
  for (const group of [...part.splitterGroups(), ...part.groups()]) {
    const inside = button(group, name, deep - 1)
    if (inside) return inside
  }
}
const panels = (p) => p.windows().flatMap((w) => [...(w.subrole() === 'AXDialog' ? [w] : []), ...w.sheets()])

const can = {
  windows({ pid }) {
    const p = program(pid)
    const under = above(pid)
    return {
      front: p.frontmost(),
      windows: p.windows().map((w) => {
        const [[x, y], [width, height]] = [w.position(), w.size()]
        return { title: w.name(), kind: w.subrole(), minimised: attribute(w, 'AXMinimized'), full: attribute(w, 'AXFullScreen'), under, x, y, w: width, h: height }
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
  size({ pid, title, w, h }) {
    program(pid).windows.whose({ name: title })[0].size = [w, h]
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
    const item = program(pid).menuBars().at(-1).menuBarItems[0]
    // (the icon hears the mouse and nothing else)
    const [[x, y], [w, h]] = [item.position(), item.size()]
    click(x + w / 2, y + h / 2)
    for (let i = 0; !item.menus.length; i++) {
      if (i === 20) throw new Error(`its menu doesn’t open: the icon is ${w} × ${h} at ${x}, ${y}`)
      delay(0.1)
    }
    let menu = item.menus[0]
    // (every menu that opens on the way: its lines, without the greyed ones and what's between them)
    const levels = []
    for (const [i, name] of path.entries()) {
      const lines = menu.menuItems().filter((l) => l.name() && l.enabled())
      levels.push(lines.map((l) => l.name()))
      const line = lines[levels[i].indexOf(name)]
      if (!line) {
        for (let n = 0; n <= i; n++) Application('System Events').keyCode(53)
        return { levels, picked: false }
      }
      line.click()
      delay(0.3)
      if (i < path.length - 1) menu = line.menus[0]
    }
    return { levels, picked: true }
  },
  /** What the menu bar and the Dock leave of the screen, measured from its upper left corner */
  room() {
    const [all, free] = [$.NSScreen.mainScreen.frame, $.NSScreen.mainScreen.visibleFrame]
    return { x: free.origin.x, y: all.size.height - free.origin.y - free.size.height, w: free.size.width, h: free.size.height }
  },
  /** The whole screen, measured the same way */
  screen() {
    const { width: w, height: h } = $.NSScreen.mainScreen.frame.size
    return { all: { x: 0, y: 0, w, h } }
  },
  /** Somebody works in this program now */
  front({ of }) {
    program(of).frontmost = true
    return {}
  },
  place({ pid, title, x, y, w, h }) {
    const it = program(pid).windows.whose({ name: title })[0]
    it.position = [x, y]
    it.size = [w, h]
    it.position = [x, y]
    return {}
  },
  /** The Dock's upper edge at this moment, also while it hides (it's below the screen's then) */
  dock() {
    const icons = Application('System Events').processes.byName('Dock').lists[0]
    return { top: icons.position()[1], high: icons.size()[1] }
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
  'work in finder'() {
    Application('Finder').activate()
    return {}
  },
  'close folders'() {
    Application('Finder').finderWindows().forEach((w) => w.close())
    return {}
  },
  /** An open or save panel: a window of its own, or a sheet */
  panels({ pid }) {
    return { panels: panels(program(pid)).map((it) => `${it.role()} ${it.name() ?? ''}`.trim()) }
  },
  'close panels'({ pid }) {
    for (const panel of panels(program(pid))) {
      const cancel = button(panel, 'Cancel')
      if (!cancel) throw new Error(`it has no Cancel: ${panel.buttons().map((b) => b.name())}`)
      cancel.click()
    }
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
