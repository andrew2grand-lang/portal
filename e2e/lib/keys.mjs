/* The books on every key of the window (Mission 11 §1.1): which ones were on screen, which were
   pressed, and what was looked at then. A key that was on screen and never checked fails the
   run, unless the list of exceptions has it, with the reason. */

/** What some keys say for a moment once they’re pressed, and what they’re called */
const ANSWERS = { Copied: 'Copy', 'Adding…': 'Add', 'Saving…': 'Save', 'Keeping…': 'Keep on Shelf' }

export class Ledger {
  #seen = new Map()
  #checked = new Map()
  #tried = new Set()
  #covered = new Map()
  #pretenders = new Map()
  #slips = []
  #names = []

  constructor({ os = process.platform } = {}) {
    this.os = os
  }

  /** Words that change from run to run (a computer's name, a file's) and what stands for them */
  calls(stand, words) {
    this.#names.push(...words.map((w) => [w, stand]))
    this.#names.sort(([a], [b]) => b.length - a.length)
  }

  /** The words that stand for one of these */
  names = (...stands) => this.#names.filter(([, stand]) => stands.includes(stand)).map(([word]) => word)

  /** The same words for the same key, whatever it's about this time: one file or many (what came
      together is one row, "Remove 3 files from history"); one screen, whether it finds none or no others */
  plain(text) {
    for (const [word, stand] of this.#names) text = text.replaceAll(word, stand)
    return text
      .replace(/\d+/g, 'N')
      .replace(/\bN (added )?(file|item|folder)s?\b/g, (_, added = '') => `N ${added}items`)
      .replace(/(Remove|Don’t send) N items/, '$1 <item>')
      .replace('No other computers found', 'No computers found')
  }

  /** "Received · Copy": where it is and what it's called; what it is, when it isn't a button.
      (Some answer in place, for a moment: Copy says "Copied", Save "Saving…".) */
  id({ place, name, role }) {
    const called = ANSWERS[name] ?? this.plain(name)
    return `${this.plain(place)} · ${called || '(no name)'}${role === 'button' ? '' : ` (${role})`}`
  }

  saw(keys, where) {
    for (const key of keys) {
      const id = this.id(key)
      if (!this.#seen.has(id)) this.#seen.set(id, where)
      if (key.by && !key.popup && !this.#covered.has(id)) this.#covered.set(id, { by: key.by, where })
    }
  }

  /** What looks like a key there, and does nothing when it's pressed */
  pretends(all, where) {
    for (const what of all.map((w) => this.plain(w))) if (!this.#pretenders.has(what)) this.#pretenders.set(what, where)
  }

  /** Pressed. Unless `checked` follows, what it should do didn't happen, and the check it was
      pressed for has failed and says so. */
  tried(key) {
    this.#tried.add(this.id(key))
  }

  /** It moved away just as the mouse came, and `got` was pressed instead: nothing that fails (it's
      pressed once more), and worth knowing */
  slipped(key, got) {
    this.#slips.push({ key: this.id(key), got: this.plain(got) })
  }

  checked(key, what) {
    const id = this.id(key)
    if (!this.#checked.has(id)) this.#checked.set(id, new Set())
    this.#checked.get(id).add(what)
  }

  /** A menu of the system's, the one beside the clock: its lines count like the keys of the window.
      `levels`: the lines of each menu that opened, the first one first; `path`: what was picked, in
      the check `during`, which says whether it did what it should */
  menu(place, levels, path, during) {
    for (const [i, lines] of levels.entries()) {
      const here = [place, ...path.slice(0, i)].join(', ')
      const key = (name) => ({ place: here, name, role: 'button' })
      this.saw(lines.map(key), here)
      if (path[i]) this.checked(key(path[i]), i < path.length - 1 ? 'its own menu opens' : `what the check “${during}” says`)
    }
  }

  /** `exceptions`: `{ key, why, on?: [systems], rare?: not on screen in every run }` */
  verdict(exceptions) {
    const here = exceptions.filter((e) => !e.on || e.on.includes(this.os))
    const excepted = new Set(here.map((e) => e.key))
    const sorted = (map, show) => [...map].sort(([a], [b]) => a.localeCompare(b)).map(show)
    const idle = here.flatMap((e) => {
      if (this.#checked.has(e.key)) return [{ key: e.key, but: 'it’s pressed and checked' }]
      return this.#seen.has(e.key) || e.rare ? [] : [{ key: e.key, but: 'it’s never on screen' }]
    })
    return {
      keys: Object.fromEntries(sorted(this.#checked, ([id, what]) => [id, [...what]])),
      vain: [...this.#tried].filter((id) => !this.#checked.has(id)).sort(),
      unchecked: sorted(this.#seen, ([key, where]) => ({ key, where })).filter(({ key }) => !this.#checked.has(key) && !this.#tried.has(key) && !excepted.has(key)),
      covered: sorted(this.#covered, ([key, how]) => ({ key, ...how })),
      pretenders: sorted(this.#pretenders, ([what, where]) => ({ what, where })),
      slips: this.#slips,
      idle,
      exceptions: here,
    }
  }
}
