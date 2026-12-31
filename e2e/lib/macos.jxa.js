/* What the end-to-end test asks macOS itself (e2e/lib/system.mjs): is the window really on screen,
   what is really on the clipboard, what has Finder selected. It never asks Ithmo, and it never asks
   for anybody else's windows, or which one is in front.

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
    const all = () =>
      p.windows().map((w) => {
        const [[x, y], [width, height]] = [w.position(), w.size()]
        return { title: w.name(), kind: w.subrole(), minimised: attribute(w, 'AXMinimized'), full: attribute(w, 'AXFullScreen'), x, y, w: width, h: height }
      })
    // (macOS counts them, first to last: one that goes while they're asked leaves a number that's no window
    // any more, "Invalid index". Then they're counted anew)
    for (let again = 4; ; again--)
      try {
        return { windows: all() }
      } catch (e) {
        if (!again || !/index|-1719|-1728/i.test(String(e))) throw e
        delay(0.15)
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
  click({ x, y }) {
    click(x, y)
    return {}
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
  /** Quit, in the menu that this program's icon in the Dock has */
  /** "quit", with the reason that the Mac gives when somebody logs out ('why?': 'rlgo') */
  'end session'({ pid }) {
    const code = (four) => [...four].reduce((n, c) => n * 256 + c.charCodeAt(0), 0)
    const to = $.NSAppleEventDescriptor.descriptorWithProcessIdentifier(pid)
    const event = $.NSAppleEventDescriptor.appleEventWithEventClassEventIDTargetDescriptorReturnIDTransactionID(code('aevt'), code('quit'), to, -1, 0)
    event.setAttributeDescriptorForKeyword($.NSAppleEventDescriptor.descriptorWithEnumCode(code('rlgo')), code('why?'))
    const noAnswer = 1
    event.sendEventWithOptionsTimeoutError(noAnswer, 5, null)
    return {}
  },
  'quit in the dock'({ pid }) {
    const icons = Application('System Events').processes.byName('Dock').lists[0].uiElements()
    const names = ['Ithmo', program(pid).name()]
    const icon = icons.find((i) => i.subrole() === 'AXApplicationDockItem' && names.includes(i.name()))
    if (!icon) throw new Error(`it isn’t in the Dock: ${icons.map((i) => i.name()).join(', ')}`)
    icon.actions.byName('AXShowMenu').perform()
    for (let i = 0; !icon.menus.length; i++) {
      if (i === 20) throw new Error('its menu in the Dock doesn’t open')
      delay(0.1)
    }
    const lines = icon.menus[0].menuItems()
    const quit = lines.find((l) => l.name() === 'Quit')
    if (!quit) throw new Error(`there’s no Quit in it: ${lines.map((l) => l.name()).join(', ')}`)
    quit.click()
    return {}
  },
  clipboard() {
    const files = ObjC.deepUnwrap(pasteboard().propertyListForType('NSFilenamesPboardType'))
    const kinds = ObjC.deepUnwrap(pasteboard().pasteboardItems.valueForKey('types')) ?? []
    const picture = ObjC.deepUnwrap(pasteboard().types)?.some((t) => /png|tiff/i.test(t)) ? $.NSImage.alloc.initWithPasteboard(pasteboard()).representations.objectAtIndex(0) : null
    return { files: files ?? [], text: ObjC.unwrap(pasteboard().stringForType('public.utf8-plain-text')) ?? null, picture: picture && [Number(picture.pixelsWide), Number(picture.pixelsHigh)], secret: kinds.flat().includes(SECRET) }
  },
  copy({ text, textOf, files, private: secret }) {
    void pasteboard().clearContents // (without brackets: that's how this bridge calls it)
    if (files) {
      pasteboard().writeObjects($(files.map((f) => $.NSURL.fileURLWithPath(f))))
      // (over at once, this program took the second file with it: 11 times of 24 only the first was there)
      delay(0.4)
    }
    else pasteboard().setStringForType(textOf ? $.NSString.stringWithContentsOfFileEncodingError(textOf, $.NSUTF8StringEncoding, null) : $(text), 'public.utf8-plain-text')
    if (secret) pasteboard().setStringForType($(''), SECRET)
    return {}
  },
  /** Words copied while this program is in front, with nothing beside them, and at once on to another one: as fast as
      somebody can press the keys. (Which window it is nobody asks: programs come forward as a whole) */
  'copy and go on'({ text, from, to }) {
    const programs = Application('System Events').processes
    programs.byName(from).frontmost = true
    delay(0.9)
    void pasteboard().clearContents
    pasteboard().setStringForType($(text), 'public.utf8-plain-text')
    delay(0.05)
    programs.byName(to).frontmost = true
    return {}
  },
  'to the front'({ name }) {
    Application('System Events').processes.byName(name).frontmost = true
    delay(0.9)
    return {}
  },
  folders() {
    const finder = Application('Finder')
    const path = (item) => decodeURIComponent(item.url().replace(/^file:\/\//, '')).replace(/\/$/, '')
    return { folders: finder.finderWindows().map((w) => ({ path: path(w.target()), selected: [] })), selected: finder.selection().map(path) }
  },
  'work in finder'() {
    // (over all of the screen: whatever is seen then has really come in front of it)
    const free = $.NSScreen.mainScreen.visibleFrame
    const top = $.NSScreen.mainScreen.frame.size.height - free.origin.y - free.size.height
    Application('Finder').finderWindows[0].bounds = { x: free.origin.x, y: top, width: free.size.width, height: free.size.height }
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
