/* Help (Mission 10 §6, Mission 11 §11.1): seven topics, each a short list of questions. The owner:
   "the info is there, but then it's sort of gray and blurred … what they should do next." So an
   answer's first line says what to do, why comes second if it's needed at all, and an answer that
   sends somebody somewhere has a key that goes there. It never says what is no longer true. */
import { describe, expect, it } from 'vitest'
import { HELP_TOPIC_IDS, TIPS_AGAIN, helpTopics, offersTips, searchHelp } from './help'
import type { HelpQuestion } from './help'
import type { UpdateInfo } from './types'
import { restartLabel } from './updates'

const SIDES = ['mac', 'win'] as const
const all = helpTopics
const questions = (side: 'mac' | 'win') => all(side).flatMap((t) => t.questions)
const whole = (x: HelpQuestion) => [x.a, x.why].filter(Boolean).join(' ')
const about = (side: 'mac' | 'win', q: RegExp) => questions(side).find((x) => q.test(x.q))!
const each = (check: (x: HelpQuestion, side: 'mac' | 'win') => void) => SIDES.forEach((side) => questions(side).forEach((x) => check(x, side)))

describe('the seven topics', () => {
  it('are these, in this order', () => {
    expect(HELP_TOPIC_IDS).toEqual(['Getting started', 'Sending files', 'Clipboard', 'Shelf', 'Connection and speed', 'Privacy', 'Report a problem'])
    for (const side of SIDES) expect(all(side).map((t) => t.title)).toEqual(HELP_TOPIC_IDS)
  })
  it('each has a few questions, asked once', () => {
    for (const side of SIDES) {
      for (const t of all(side)) {
        expect(t.questions.length, t.title).toBeGreaterThanOrEqual(2)
        expect(t.questions.length, t.title).toBeLessThanOrEqual(6)
      }
      expect(new Set(questions(side).map((x) => x.q)).size).toBe(questions(side).length)
    }
  })
})

// The owner: "There's a lot of stuff in this help section, so we can't go over that amount already."
describe('no more than there was, and shorter', () => {
  it('29 questions at most', () => {
    for (const side of SIDES) expect(questions(side).length).toBeLessThanOrEqual(29)
  })
  it('the first line in 90 letters at most, all of an answer in 220', () => {
    each((x) => {
      expect(x.a.length, x.a).toBeLessThanOrEqual(90)
      expect(whole(x).length, whole(x)).toBeLessThanOrEqual(220)
    })
  })
  it('all answers together in 3,000 letters (they were 3,309 on a Mac and 3,244 on Windows)', () => {
    for (const side of SIDES) expect(questions(side).reduce((n, x) => n + whole(x).length, 0), side).toBeLessThanOrEqual(3000)
  })
  it('short sentences: 100 letters at most', () => {
    each((x) => whole(x).split(/(?<=[.!?]) /).forEach((s) => expect(s.length, s).toBeLessThanOrEqual(100)))
  })
})

// Mission 12, item 24: "What can't be told, Help and the clipboard question say honestly"
describe('what isn’t sent', () => {
  it('doesn’t promise more than Ithmo can tell', () => {
    const x = about('win', /^What isn’t sent/)
    expect(x.a).toMatch(/passwords Ithmo can tell/)
    expect(x.why).toMatch(/A password on a web page looks like any text, and goes/)
  })
  // (28 December 2026, with the browsers of a real Mac)
  it('says of a Mac which browsers’ passwords stay there, and which go', () => {
    const x = about('mac', /^What isn’t sent/)
    expect(x.a).toMatch(/passwords saved in Chrome or Edge/)
    expect(x.why).toMatch(/Passwords from web pages, Safari and Firefox go\./)
  })
})

describe('the first line says what to do', () => {
  it('to anybody who asks how, or what now', () => {
    const DO = /^(Open|Press|Turn on|Drop|Right-click|Wake|Use|Move|Answer|Nothing to do)\b/
    each((x) => {
      if (/^How do I|What now|^Why is|^No |^My |dropped|doesn’t work/.test(x.q)) expect(x.a, x.q).toMatch(DO)
    })
  })
  it('and says yes or no first, to who asks for that', () => {
    each((x) => /^(Can I|Does)/.test(x.q) && expect(x.a, x.q).toMatch(/^(Yes|No)[.:,]/))
  })
})

describe('an answer that sends somebody somewhere has a key that goes there', () => {
  /** What an answer names, and the key for it */
  const PLACES: [RegExp, (x: HelpQuestion) => boolean][] = [
    [/Settings → Devices/, (x) => !!x.keys?.some((k) => 'panel' in k && k.panel === 'settings' && k.tab === 'devices')],
    [/Settings → Received files/, (x) => !!x.keys?.some((k) => 'panel' in k && k.panel === 'settings' && k.tab === 'received')],
    [/Settings → Advanced/, (x) => !!x.keys?.some((k) => 'panel' in k && k.panel === 'advanced')],
    [/(in|Open) Settings\b(?! →)/, (x) => !!x.keys?.some((k) => 'panel' in k && k.panel === 'settings')],
    [/\bOpen (Clipboard|History|Details)\b/, (x) => !!x.keys?.some((k) => 'panel' in k && x.a.toLowerCase().includes(`open ${k.panel}`))],
    [/System Settings|Local Network/, (x) => !!x.keys?.some((k) => 'url' in k)],
    [/Connection check/, (x) => !!x.keys?.some((k) => 'panel' in k && k.panel === 'doctor')],
    [/type its address/i, (x) => !!x.keys?.some((k) => 'panel' in k && k.panel === 'connect')],
    [/Report a problem/, (x) => !!x.keys?.some((k) => 'does' in k && k.does === 'report')],
  ]
  it('every place that’s named', () => {
    each((x) => PLACES.forEach(([named, goes]) => named.test(whole(x)) && expect(goes(x), `${x.q}: no key for ${named}`).toBe(true)))
  })
  it('two keys at most, each saying where it goes', () => {
    each((x) => {
      expect(x.keys?.length ?? 0, x.q).toBeLessThanOrEqual(2)
      x.keys?.forEach((k) => {
        expect(k.label.length, k.label).toBeLessThanOrEqual(30)
        if ('panel' in k && k.panel === 'settings') expect(k.label).toMatch(/^Open Settings/)
      })
    })
  })
  // (Mission 12, item 40: the key itself stands on Help's first page, below the topics)
  it('one answer says where Show tips again is, and it’s found by its name; the report has its key', () => {
    for (const side of SIDES) {
      expect(questions(side).filter((x) => x.a.includes(TIPS_AGAIN)).map((x) => x.q)).toEqual(['How do I see the tips again?'])
      expect(offersTips(helpTopics(side))).toBe(true)
      expect(offersTips(searchHelp(helpTopics(side), 'show tips'))).toBe(true)
      expect(offersTips(searchHelp(helpTopics(side), 'wi-fi'))).toBe(false)
    }
    expect(about('win', /report it/).keys).toEqual([{ label: 'Report a problem', does: 'report' }])
  })
})

describe('true for this version', () => {
  const text = (side: 'mac' | 'win') => questions(side).map(whole).join('\n')
  it('never says what is no longer true', () => {
    for (const side of SIDES) {
      expect(text(side)).not.toMatch(/\btour\b/i)
      expect(text(side)).not.toMatch(/\bundo\b/i) // the Shelf's Undo row is gone (Mission 10 §5)
      expect(text(side)).not.toMatch(/test builds/i) // hidden while every release is a beta (§8)
      // "computer" (the Settings tab is named Devices; phones and TVs on the Wi-Fi are devices)
      expect(text(side).replace('other devices slow Wi-Fi down', '')).not.toMatch(/\bdevices?\b/)
      expect(text(side)).not.toMatch(/feedback|e-?mail/i) // there's no address to write to (Mission 11 §11.2)
      expect(text(side)).not.toMatch(/try now|send something else/i)
    }
  })
  it('a send goes on by itself, also after a restart; files added to it go with it', () => {
    const dropped = about('mac', /Wi-Fi dropped/)
    expect(whole(dropped)).toMatch(/by itself/)
    expect(whole(dropped)).toMatch(/restart/)
    expect(whole(about('mac', /send files\?/))).toMatch(/while it sends/)
  })
  it('only a person’s pause waits, for that person', () => {
    expect(whole(about('mac', /pause or cancel/))).toMatch(/Only the computer that paused it can resume it/)
  })
  it('and nothing waits for longer than 24 hours, as the transfer’s own screen says (decision 405)', () => {
    for (const q of [/pause or cancel/, /Wi-Fi dropped/]) expect(whole(about('win', q))).toMatch(/24 hours/)
  })
  it('the key to paste with is the one of the computer it’s pasted on, whichever Help is read on', () => {
    for (const side of SIDES) expect(about(side, /^How does it work/).a).toMatch(/⌘V on a Mac, Ctrl\+V on a PC/)
  })
  it('names only what’s there: with one computer there’s no + at the top, and no digits before Show code', () => {
    const add = about('mac', /add another computer/)
    expect(whole(add)).not.toMatch(/\+/)
    expect(add.keys).toEqual([{ label: 'Pair another computer', panel: 'add' }])
    expect(whole(about('win', /pair my other/))).toMatch(/Show code/)
  })
  it('calls the key that installs an update what it’s called', () => {
    expect(whole(about('mac', /How do I update/))).toContain(`${restartLabel({ state: 'ready' } as UpdateInfo)}.`)
  })
  it('knows that where files go can be chosen when they arrive, too (§8.2)', () => {
    expect(whole(about('mac', /received files go/))).toMatch(/or where you chose/)
  })
  // (Mission 12, item 23: the pop-up with that key comes up every time, so it needs no way there)
  it('a private copy isn’t sent by itself; Send anyway sends that one (decision 649)', () => {
    for (const side of SIDES) {
      const x = helpTopics(side).flatMap((t) => t.questions).find((q) => /mark as private/.test(q.a))!
      expect(`${x.q} ${x.a} ${x.why}`).not.toMatch(/never/i)
      expect(x.why).toContain('Send anyway')
    }
  })
  it('a report hides names, and says who to send it to', () => {
    // (the same words as beside the switch in the sheet)
    expect(whole(about('mac', /report it/))).toMatch(/Names, addresses and file names are hidden/)
    expect(whole(about('mac', /report it/))).toMatch(/whoever gave you Ithmo/)
  })
  it('says the right thing for each system', () => {
    expect(text('mac')).toMatch(/Finder/)
    expect(text('mac')).toMatch(/⌘V/)
    expect(text('win')).toMatch(/File Explorer/)
    expect(text('win')).toMatch(/Show more options/)
    expect(text('win')).toMatch(/Ctrl\+V/)
    expect(text('win')).not.toMatch(/Finder|System Settings/)
    expect(about('win', /No computers/).keys?.some((k) => 'url' in k)).toBeFalsy()
  })
  it('the Shelf says its × is a double press', () => {
    expect(whole(about('mac', /remove something/))).toMatch(/× and then the red Remove/)
  })
})

describe('searching', () => {
  it('no words, everything; words, the questions that hold all of them, with their topic', () => {
    expect(searchHelp(all('mac'), '').map((t) => t.title)).toEqual(HELP_TOPIC_IDS)
    const hits = searchHelp(all('mac'), 'router slow')
    expect(hits.map((t) => t.title)).toEqual(['Connection and speed'])
    expect(hits[0].questions.map((x) => x.q)).toEqual(['Why is it slow?'])
    expect(searchHelp(all('mac'), 'zzzz nothing')).toEqual([])
  })
  it('finds what only the second line says', () => {
    expect(searchHelp(all('mac'), 'encrypted server').flatMap((t) => t.questions).map((x) => x.q)).toEqual(['Does anything go through a server?'])
    expect(searchHelp(all('win'), 'guest school').length).toBe(1)
  })
})
