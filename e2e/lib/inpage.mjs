/* What the end-to-end test does inside the page (Mission 11 §1.1): it finds every key a person
   could press, says where each one is, and whether a mouse would reach it there.

   The text of `inPage` is sent into the page as it is (page.mjs), so it uses nothing from outside
   itself, and nothing that waits: a hidden window draws no frames. */

export function inPage() {
  const KEYS =
    'button, a[href], summary, input:not([type="hidden"]), textarea, select, [contenteditable="true"], ' +
    '[role="button"], [role="switch"], [role="checkbox"], [role="radio"], [role="tab"], [role="menuitem"], [role="option"], [role="slider"]'
  const tidy = (text) => (text ?? '').replace(/\s+/g, ' ').trim()

  const faint = (el) => Number(getComputedStyle(el).opacity) < 0.05
  /** There to be pressed. Its own opacity doesn't count: a row's × only shows under the mouse,
      and a switch's input is drawn by what's beside it. */
  const shown = (el) => {
    const r = el.getBoundingClientRect()
    if (r.width < 2 || r.height < 2 || !el.checkVisibility({ visibilityProperty: true })) return false
    if (faint(el) && getComputedStyle(el).pointerEvents === 'none') return false
    for (let n = el.parentElement; n; n = n.parentElement) if (faint(n)) return false
    return true
  }

  /** The lines written in it, without icons, badges and what's only drawn */
  const lines = (el) => {
    let text = ''
    const walk = (n) => {
      if (n.nodeType === Node.TEXT_NODE) text += n.data.replace(/\s+/g, ' ')
      if (n.nodeType !== Node.ELEMENT_NODE) return
      if (n.getAttribute('aria-hidden') === 'true' || n.getAttribute('role') === 'status') return void (text += ' ')
      const line = !getComputedStyle(n).display.startsWith('inline')
      if (line) text += '\n'
      n.childNodes.forEach(walk)
      if (line) text += '\n'
    }
    el.childNodes.forEach(walk)
    return text.split('\n').map(tidy).filter(Boolean)
  }

  /** What a screen reader calls it, near enough; of several lines (a choice and what it means), the first */
  const nameOf = (el) => {
    // (a computer's tile: its name, without how it goes right now, "Desk PC, Connected")
    if (el.getAttribute('role') === 'checkbox' && el.closest('[data-picker]')) return el.title.replace(/, [^,]*$/, '')
    const by = (el.getAttribute('aria-labelledby') ?? '').split(/\s+/).map((id) => tidy(document.getElementById(id)?.textContent))
    const label = by.join(' ').trim() || tidy(el.getAttribute('aria-label'))
    if (label) return label
    const own = el.labels?.length ? lines(el.labels[0]) : lines(el)
    return own[0] ?? tidy(el.getAttribute('title') ?? el.getAttribute('placeholder'))
  }

  const roleOf = (el) => {
    const role = el.getAttribute('role')
    if (role) return role
    const tag = el.tagName.toLowerCase()
    if (tag === 'a') return 'link'
    if (tag === 'summary') return 'button'
    if (tag === 'input' && ['checkbox', 'radio'].includes(el.type)) return el.type
    return ['input', 'textarea', 'select'].includes(tag) || el.isContentEditable ? 'field' : 'button'
  }

  // (in a wide window, as in full screen on a Mac, the send list says "Ready to send" and "5 items ready to send"
  // (Mission 12, item 6): the same list, with the same keys, so it has one name here)
  const heading = (within) => {
    const title = tidy([...within.querySelectorAll('h1, h2, h3')].find(shown)?.textContent)
    return title === 'Ready to send' ? '1 item' : title?.replace(/^(\d[\d,]* items) ready to send$/, '$1')
  }
  /** A page's own title above the screen, beside its Done or Back ("Settings", "Advanced") */
  const pageTitle = () => tidy([...document.querySelectorAll('h2')].find((h) => shown(h) && !h.closest('[data-stage-view], [role="dialog"]'))?.textContent)

  /** The part of the window it's in: the same key in another place is another key */
  const placeOf = (el) => {
    const label = window.__TAURI_INTERNALS__?.metadata?.currentWindow?.label ?? 'main'
    const card = el.closest('[role="group"][aria-label]:has(textarea)')
    return `${label === 'main' ? '' : `Small window “${label}”, `}${partOf(el)}${card ? `, ${nameOf(card)}` : ''}`
  }
  const partOf = (el) => {
    const dialog = el.closest('[role="dialog"]')
    if (dialog) return `“${nameOf(dialog) || heading(dialog)}”`
    const menu = el.closest('[role="menu"]')
    if (menu) return `Menu “${nameOf(menu)}”`
    if (el.closest('header')) return 'Title bar'
    if (el.closest('[aria-label="Places"]')) return 'Places'
    if (el.closest('[data-picker]')) return 'Computers'
    // What failed or needs a decision stands in a note, with keys of its own; a first-time tip where a note would
    for (const [what, note] of [['Note', el.closest('[data-note-kind="note"]')], ['Tip', el.closest('[data-note-kind="tip"]')]])
      if (note) return el.getAttribute('aria-label') === 'Dismiss' ? what : `${what} “${tidy(note.querySelector('[data-note-title]')?.textContent)}”`
    const view = el.closest('[data-stage-view]')
    // What's around the screen (Details, History, the clipboard switch, what asks for a decision)
    // is the window's. The welcome has no stage; Settings has its heading above it, beside Done
    const staged = document.querySelector('[data-stage-view]')
    if (!view && staged && !el.parentElement.querySelector(':scope > h2')) return 'Window'
    // Several transfers at a time: a key belongs to its row, whatever the others do meanwhile
    const rows = view?.querySelector('ul[aria-label="Transfers"]')
    if (rows) return `Several transfers${rows.contains(el) ? `, ${tidy(el.closest('li').querySelector('p')?.textContent)}` : ''}`
    const place = pageTitle() || heading(view ?? document.body) || 'Window'
    const tab = el.getAttribute('role') === 'tab' ? null : view?.querySelector('[role="tab"][aria-selected="true"]')
    // Two keys on one screen can do the same: what came is opened by its picture and by its name, and
    // more is added from the top and from the tile after the last one. Each has to be pressed
    const part = el.closest('[data-hero]') ? ', the picture' : el.closest('[aria-label="Send list"]') ? ', the list' : ''
    return `${place}${tab ? `, ${nameOf(tab)}` : ''}${part}`
  }

  /** What's drawn for it: a switch's own input is invisible, its row is what's pressed */
  const bodyOf = (el) => (!faint(el) && el.getBoundingClientRect().width > 4 ? el : (el.labels?.[0] ?? el.closest('label') ?? el))

  /** A few words on an element, for whoever reads the report */
  const describe = (el) => {
    if (!el) return 'nothing'
    const key = el.closest(KEYS)
    if (key) return `the key “${nameOf(key)}”`
    if (el.closest('[data-note-kind]')) return 'the pop-up'
    const words = tidy(el.textContent).slice(0, 60)
    return `<${el.tagName.toLowerCase()} class="${tidy(String(el.className?.baseVal ?? el.className)).slice(0, 60)}">${words ? ` “${words}”` : ''}`
  }

  /** Where to put the mouse so that this key gets the press: its middle, or a free spot beside
      what else sits on it (a tile with its own ×). `by` says what's in the way. */
  const spot = (el) => {
    const body = bodyOf(el)
    const r = body.getBoundingClientRect()
    let by = null
    for (const [fx, fy] of [[0.5, 0.5], [0.25, 0.5], [0.75, 0.5], [0.5, 0.25], [0.5, 0.75], [0.12, 0.5], [0.88, 0.5]]) {
      const [x, y] = [r.left + r.width * fx, r.top + r.height * fy]
      if (x < 0 || y < 0 || x >= innerWidth || y >= innerHeight) {
        by ??= 'the edge of the window'
        continue
      }
      const top = document.elementFromPoint(x, y)
      const key = top?.closest(KEYS)
      if (top && body.contains(top) && (!key || key === el || !body.contains(key) || key.contains(el))) return { x, y }
      by ??= describe(top)
    }
    return { by }
  }

  const scrollers = (el) => {
    const all = []
    for (let n = el.parentElement; n; n = n.parentElement) if (n.scrollHeight > n.clientHeight + 1 || n.scrollWidth > n.clientWidth + 1) all.push(n)
    return all
  }
  const scrolledTo = (el, block) => {
    bodyOf(el).scrollIntoView({ block, inline: 'nearest', behavior: 'instant' })
    return spot(el)
  }
  /** The same after scrolling it into sight, if that's what it takes */
  const reach = (el) => {
    let at = spot(el)
    if (at.by && scrollers(el).length) at = scrolledTo(el, 'nearest')
    if (at.by && scrollers(el).length) at = scrolledTo(el, 'center')
    return at
  }

  const last = (selector) => [...document.querySelectorAll(selector)].filter(shown).at(-1)

  /** The last press as the page heard it: each event, with the way from what was under the mouse up
      to the window, as it was just then (a key may draw its icon anew once it's pressed) */
  let heard = []
  for (const type of ['pointerdown', 'contextmenu', 'click'])
    window.addEventListener(
      type,
      (e) => {
        if (type === 'pointerdown') heard = []
        heard.push({ type, way: e.composedPath() })
      },
      true,
    )

  /* What the page asks of Ithmo and of the system, as it goes out: which file was Finder told to
     show? (Tauri sends every command with `fetch`, looked up when it's called.) */
  const asked = []
  const send = window.fetch
  window.fetch = function (to, how) {
    const [, cmd] = /^(?:ipc:\/\/localhost|https?:\/\/ipc\.localhost)\/(.+)$/.exec(String(to)) ?? []
    if (cmd && cmd !== 'portal_snapshot') {
      let args = null
      try {
        args = JSON.parse(how.body)
      } catch {
        // (bytes, or nothing)
      }
      asked.push({ cmd: decodeURIComponent(cmd), args })
      if (asked.length > 300) asked.shift()
    }
    return send.apply(window, arguments)
  }

  /** What every event of a mouse says about where it is: in the page, and on the screen (the grid
      tells by that whether the mouse moved, or the page under it) */
  const mouseAt = (x, y) => ({ bubbles: true, cancelable: true, composed: true, view: window, clientX: x, clientY: y, screenX: window.screenX + x, screenY: window.screenY + y })

  const e2e = (window.__e2e = {
    found: [],

    /** Every call of this command since `forget` */
    asked: (cmd) => asked.filter((a) => a.cmd === cmd).map((a) => a.args),
    forget: () => void ([asked.length, heard] = [0, []]),

    /** Every key on screen now. Under an open dialog nothing counts but the dialog; with a menu or
        a small card open (they go with the next press beside them), only what's still free. */
    keys() {
      const dialog = last('[role="dialog"][aria-modal="true"]')
      const menu = last('[role="menu"], [role="dialog"]:not([aria-modal="true"])')
      const view = [...document.querySelectorAll('[data-stage-view]')].at(-1)
      e2e.found = []
      const keys = []
      for (const el of (dialog ?? document).querySelectorAll(KEYS)) {
        // (a screen on its way out, for the length of its animation)
        const itsView = el.closest('[data-stage-view]')
        if (!shown(bodyOf(el)) || (itsView && itsView !== view)) continue
        const before = scrollers(el).map((s) => [s, s.scrollLeft, s.scrollTop])
        const { x, y, by } = menu && !menu.contains(el) ? spot(el) : reach(el)
        for (const [s, left, top] of before) s.scrollTo({ left, top, behavior: 'instant' })
        if (by && menu && !menu.contains(el)) continue
        const on = el.checked ?? { true: true, false: false }[el.getAttribute('aria-checked') ?? el.getAttribute('aria-pressed') ?? el.getAttribute('aria-selected')]
        keys.push({
          n: e2e.found.push(el) - 1,
          place: placeOf(el),
          role: roleOf(el),
          name: nameOf(el),
          off: el.disabled === true || el.getAttribute('aria-disabled') === 'true',
          faint: bodyOf(el) === el && faint(el),
          on: on ?? null,
          x: x ?? null,
          y: y ?? null,
          by: by ?? null,
          popup: by === 'the pop-up',
        })
      }
      return keys
    },

    /** Where to press key `n` of the last `keys()`, scrolled into sight; null once it's gone */
    aim(n) {
      const el = e2e.found[n]
      if (!el?.isConnected || !shown(bodyOf(el))) return null
      return { ...reach(el), off: el.disabled === true || el.getAttribute('aria-disabled') === 'true', faint: bodyOf(el) === el && faint(el) }
    },

    /** What got the last press, if that wasn't key `n`: it can move on just as the mouse comes, or
        between down and up. (Null: the key got it. It may be gone now, as some are once they're pressed.) */
    missed(n) {
      const el = e2e.found[n]
      const [down, click] = ['pointerdown', 'click'].map((type) => heard.find((h) => h.type === type)?.way)
      if (!el || !down) return null
      const past = [down, click].find((way) => way && !way.includes(el) && !way.includes(bodyOf(el)))
      if (past) return describe(past[0])
      return click || !el.isConnected || !shown(bodyOf(el)) ? null : 'nothing'
    },

    /** The last press in words, for the report: what came, and on what */
    heard: () => heard.map(({ type, way }) => `${type} on ${describe(way[0])}`).join(', ') || 'nothing',

    /** What looks like a key (the pointing hand) and is none */
    pretenders() {
      const out = []
      for (const el of document.body.querySelectorAll('*')) {
        if (getComputedStyle(el).cursor !== 'pointer' || el.closest(`${KEYS}, label`) || !shown(el)) continue
        if (el.parentElement && getComputedStyle(el.parentElement).cursor === 'pointer') continue
        out.push(describe(el))
      }
      return out
    },

    /** What's written there that is no key itself: a row, to press with the right button. The last
        one with these words, scrolled into sight. */
    words(text) {
      const el = [...document.body.querySelectorAll('*')].filter((n) => tidy(n.textContent).includes(text) && !n.closest('[role="status"]') && shown(n)).at(-1)
      if (!el) return null
      el.scrollIntoView({ block: 'nearest', behavior: 'instant' })
      const r = el.getBoundingClientRect()
      const [x, y] = [r.left + Math.min(r.width / 2, 60), r.top + r.height / 2]
      const top = document.elementFromPoint(x, y)
      return top && (el.contains(top) || top.contains(el)) ? { x, y } : { by: describe(top) }
    },

    /** What the window says didn't work, if it says so now (in a note, or on the screen) */
    warnings: () => [...document.querySelectorAll('[data-note-kind="note"] [role="alert"], [role="status"][data-tone="warn"]')].filter(shown).map((el) => tidy(el.innerText)),

    /** The note over the window's foot: `{ title, line, keys, more }`; null when there's none. (`tip`: a first-time tip) */
    note(kind = 'note') {
      const it = last(`[data-note-kind="${kind}"]`)
      if (!it) return null
      const words = (part) => tidy(it.querySelector(part)?.textContent)
      return { title: words('[data-note-title]'), line: words('[data-note-line]'), keys: [...it.querySelectorAll('[data-note-keys] button')].map((k) => tidy(k.textContent)), more: words('[data-note-more]') }
    },

    /** On the page of Ithmo's pop-up over the desktop: what it says, how much of it is `there` (0 to 1), how far
        it has `grown` from small (0) to open (1), and where it and its keys stand in its window. Null: nothing
        shows. (With reduced motion there are two of it, and only one that counts.) */
    pop() {
      const it = [...document.querySelectorAll('[data-popup]')].find((p) => !p.inert)
      if (!it) return null
      const box = (el) => {
        const r = el.getBoundingClientRect()
        return { x: r.left, y: r.top, w: r.width, h: r.height }
      }
      const words = (piece) => tidy([...it.querySelectorAll(`[data-piece="${piece}"]:not([data-going])`)].at(-1)?.textContent)
      return {
        title: words('title'),
        line: words('line'),
        open: it.hasAttribute('data-open'),
        there: Number(getComputedStyle(it).opacity),
        grown: Number(it.style.getPropertyValue('--at')),
        dark: document.documentElement.dataset.theme === 'dark',
        box: box(it),
        keys: [...it.querySelectorAll('[data-piece="keys"]:not([data-going]) [data-does]')].map((k) => ({ does: k.dataset.does, name: k.getAttribute('aria-label') ?? tidy(k.textContent), ...box(k) })),
      }
    },
    /** Films it from now on: every frame on which something shows, with the time on the clock */
    film() {
      if (e2e.frames) return
      e2e.frames = []
      const look = () => {
        const p = e2e.pop()
        if (p) e2e.frames.push({ at: Date.now(), title: p.title, open: p.open, there: p.there, grown: p.grown, edge: p.box.y + p.box.h, middle: p.box.x + p.box.w / 2 })
        if (e2e.frames.length > 3000) e2e.frames.shift()
        requestAnimationFrame(look)
      }
      look()
    },

    /** The screen in words, for the report */
    heading: () => pageTitle() || heading([...document.querySelectorAll('[data-stage-view]')].at(-1) ?? document.body) || heading(document.body),
    /** All that's written there. (A file's name stands in two pieces, so that its end stays in sight
        where there's no room for all of it: here it's one word again.) */
    text() {
      let all = document.body.innerText
      for (const head of document.querySelectorAll('[data-ellipsis]')) {
        const tail = head.nextElementSibling
        if (tail) all = all.replace(`${head.innerText}\n${tail.innerText}`, () => head.textContent + tail.textContent)
      }
      return all
    },

    /** The line of the screen that has these words, as it's read: in one piece, without what there's
        no room for. A folder in it stands there in short; `path` is all of it (its title). */
    line(words) {
      const it = [...document.querySelectorAll('[data-stage-view] p')].filter((n) => shown(n) && n.textContent.includes(words)).at(-1)
      if (!it) return null
      const read = (n) => (n.nodeType === Node.TEXT_NODE ? n.data : n.checkVisibility() ? [...n.childNodes].map(read).join('') : '')
      return { says: tidy(read(it)), path: it.querySelector('[title]')?.title ?? null }
    },

    /** macOS: the mouse moves to here, as script events tell it */
    move(x, y) {
      document.elementFromPoint(x, y)?.dispatchEvent(new PointerEvent('pointermove', { ...mouseAt(x, y), pointerId: 1, pointerType: 'mouse', isPrimary: true }))
    },

    /** Presses with script events (macOS: no driver there moves a real mouse in the page). The
        caller has checked with `aim` that nothing else is on top at this point. */
    press(x, y) {
      const el = document.elementFromPoint(x, y)
      const at = { ...mouseAt(x, y), button: 0, detail: 1 }
      const pointer = { ...at, pointerId: 1, pointerType: 'mouse', isPrimary: true }
      e2e.move(x, y)
      el.dispatchEvent(new PointerEvent('pointerdown', { ...pointer, buttons: 1 }))
      el.dispatchEvent(new MouseEvent('mousedown', { ...at, buttons: 1 }))
      const field = el.closest('input, textarea, [contenteditable="true"]')
      if (field) field.focus()
      el.dispatchEvent(new PointerEvent('pointerup', pointer))
      el.dispatchEvent(new MouseEvent('mouseup', at))
      // (what was pressed may be gone by now: a real mouse clicks nothing then)
      if (el.isConnected) el.dispatchEvent(new MouseEvent('click', at))
    },
    menuPress(x, y) {
      const at = { ...mouseAt(x, y), button: 2, buttons: 2 }
      document.elementFromPoint(x, y).dispatchEvent(new MouseEvent('contextmenu', at))
    },
    /** Types into the field that has the keyboard, in one go */
    type(text) {
      const el = document.activeElement
      const set = Object.getOwnPropertyDescriptor(Object.getPrototypeOf(el), 'value').set
      set.call(el, text)
      el.dispatchEvent(new InputEvent('input', { bubbles: true, inputType: 'insertText', data: text }))
    },
    key(key, code, mods = {}) {
      const el = document.activeElement ?? document.body
      for (const type of ['keydown', 'keyup']) el.dispatchEvent(new KeyboardEvent(type, { key, code, bubbles: true, cancelable: true, ...mods }))
    },
  })
}
