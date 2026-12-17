/* Mission 09 §6: dropping files on the menu bar icon keeps working exactly as
   today (the owner relies on it). The drop itself is AppKit and can't run in
   a test; this guards its wiring: set up at startup, staged like "Send with
   Ithmo" (whose staging is tested in src-tauri/src/send_with.rs), and the
   menu rewrite didn't take it away. */
import { readFileSync } from 'node:fs'
import { describe, expect, it } from 'vitest'

const rust = (f: string) => readFileSync(`src-tauri/src/${f}`, 'utf8')

describe('files dropped on the menu bar icon', () => {
  it('the icon is made a drop target when the app starts', () => {
    expect(rust('lib.rs')).toMatch(/macos::accept_tray_drops\(/)
  })
  it('takes file URLs and stages them like Send with Ithmo', () => {
    const mac = rust('macos.rs')
    expect(mac).toMatch(/registerForDraggedTypes/)
    expect(mac).toMatch(/NSPasteboardTypeFileURL/)
    const perform = mac.slice(mac.indexOf('fn tray_drag_perform'), mac.indexOf('fn tray_drag_perform') + 900)
    expect(perform).toMatch(/send_with::add\(app, paths\)/)
  })
})
