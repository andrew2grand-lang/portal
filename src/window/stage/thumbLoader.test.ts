/* The thumbnail loader behind the Ready to send grid (Mission 10 §10): a few
   requests at a time, in the order tiles came into view, none for a tile that
   scrolled away before its turn, a bounded memory, and "no thumbnail" (the
   type icon) for anything that can't have one. */
import { describe, expect, it } from 'vitest'
import { createThumbLoader } from './thumbLoader'

/** A fetch we settle by hand, so the tests decide when each thumbnail "arrives" */
function manual() {
  const started: string[] = []
  const pending = new Map<string, { ok: (v: string | null) => void; fail: (e: unknown) => void }>()
  let inFlight = 0
  let peak = 0
  const fetchOne = (path: string) => {
    started.push(path)
    inFlight++
    peak = Math.max(peak, inFlight)
    return new Promise<string | null>((ok, fail) => {
      pending.set(path, {
        ok: (v) => {
          inFlight--
          ok(v)
        },
        fail: (e) => {
          inFlight--
          fail(e)
        },
      })
    })
  }
  const settle = async (path: string, url: string | null = `data:${path}`) => {
    pending.get(path)!.ok(url)
    pending.delete(path)
    await Promise.resolve()
    await Promise.resolve()
  }
  return { fetchOne, started, settle, pending, peak: () => peak }
}

describe('the thumbnail loader', () => {
  it('asks once, hands the picture over when it arrives, and tells whoever listens', async () => {
    const m = manual()
    const t = createThumbLoader(m.fetchOne)
    let told = 0
    t.subscribe(() => told++)
    expect(t.get('a.jpg')).toBeUndefined()
    t.want('a.jpg')
    t.want('a.jpg')
    expect(m.started).toEqual(['a.jpg'])
    expect(t.get('a.jpg')).toBeUndefined()
    await m.settle('a.jpg')
    expect(t.get('a.jpg')).toBe('data:a.jpg')
    expect(told).toBe(1)
    t.want('a.jpg')
    expect(m.started).toEqual(['a.jpg'])
  })

  it('never has more than its few requests in flight, in the order they were wanted', async () => {
    const m = manual()
    const t = createThumbLoader(m.fetchOne, { concurrency: 3 })
    const paths = Array.from({ length: 10 }, (_, i) => `${i}.jpg`)
    for (const p of paths) t.want(p)
    expect(m.started).toEqual(['0.jpg', '1.jpg', '2.jpg'])
    await m.settle('1.jpg')
    expect(m.started).toEqual(['0.jpg', '1.jpg', '2.jpg', '3.jpg'])
    for (const p of paths) {
      if (m.pending.has(p)) await m.settle(p)
      while (m.pending.size) for (const q of [...m.pending.keys()]) await m.settle(q)
    }
    expect(m.started).toEqual(paths)
    expect(m.peak()).toBeLessThanOrEqual(3)
    expect(paths.every((p) => t.get(p) === `data:${p}`)).toBe(true)
  })

  it('a tile that scrolls away before its turn is never asked for', async () => {
    const m = manual()
    const t = createThumbLoader(m.fetchOne, { concurrency: 1 })
    t.want('a.jpg')
    t.want('b.jpg')
    t.want('c.jpg')
    t.unwant('b.jpg')
    await m.settle('a.jpg')
    expect(m.started).toEqual(['a.jpg', 'c.jpg'])
    await m.settle('c.jpg')
    expect(t.get('b.jpg')).toBeUndefined()
  })

  it('one that has no thumbnail, or fails, keeps its icon and is not asked again', async () => {
    const m = manual()
    const t = createThumbLoader(m.fetchOne)
    t.want('IMG.heic')
    t.want('broken.jpg')
    await m.settle('IMG.heic', null)
    m.pending.get('broken.jpg')!.fail(new Error('boom'))
    await Promise.resolve()
    await Promise.resolve()
    expect(t.get('IMG.heic')).toBeNull()
    expect(t.get('broken.jpg')).toBeNull()
    t.want('IMG.heic')
    t.want('broken.jpg')
    expect(m.started).toEqual(['IMG.heic', 'broken.jpg'])
  })

  it('keeps a bounded number of pictures, the least recently wanted out first', async () => {
    const m = manual()
    const t = createThumbLoader(m.fetchOne, { concurrency: 1, keep: 3 })
    for (const p of ['1', '2', '3', '4', '5']) {
      t.want(p)
      await m.settle(p)
      t.unwant(p)
    }
    expect(['1', '2', '3', '4', '5'].map((p) => t.get(p))).toEqual([undefined, undefined, 'data:3', 'data:4', 'data:5'])
    // Wanting an old one asks again; touching a kept one saves it from going next
    t.want('3')
    t.unwant('3')
    t.want('6')
    await m.settle('6')
    t.unwant('6')
    expect(t.get('3')).toBe('data:3')
    expect(t.get('4')).toBeUndefined()
    t.want('1')
    expect(m.started.at(-1)).toBe('1')
  })

  it('what is in view is never dropped, even past the limit', async () => {
    const m = manual()
    const t = createThumbLoader(m.fetchOne, { concurrency: 5, keep: 2 })
    const paths = ['a', 'b', 'c', 'd']
    for (const p of paths) t.want(p)
    for (const p of paths) await m.settle(p)
    expect(paths.map((p) => t.get(p))).toEqual(['data:a', 'data:b', 'data:c', 'data:d'])
    t.unwant('a')
    t.unwant('b')
    t.trim()
    expect(paths.map((p) => t.get(p))).toEqual([undefined, undefined, 'data:c', 'data:d'])
  })

  it('trim lets go of everything out of view (the grid closing)', async () => {
    const m = manual()
    const t = createThumbLoader(m.fetchOne)
    t.want('a')
    await m.settle('a')
    t.unwant('a')
    t.trim()
    expect(t.get('a')).toBeUndefined()
    expect(t.stats().kept).toBe(0)
  })

  it('forget drops a removed file’s picture, and an answer that arrives after is thrown away', async () => {
    const m = manual()
    const t = createThumbLoader(m.fetchOne, { concurrency: 1 })
    t.want('a')
    t.want('b')
    t.forget('b')
    t.forget('a')
    await m.settle('a')
    expect(t.get('a')).toBeUndefined()
    expect(m.started).toEqual(['a'])
    // The same path put back later is asked for afresh
    t.want('a')
    expect(m.started).toEqual(['a', 'a'])
  })

  it('a thumbnail of a photo changes nothing about the others’ boxes: it only answers per path', async () => {
    const m = manual()
    const t = createThumbLoader(m.fetchOne)
    t.want('a')
    t.want('b')
    await m.settle('b')
    expect(t.get('a')).toBeUndefined()
    expect(t.get('b')).toBe('data:b')
  })

  it('show: what’s in view comes first, whatever was waiting before it, and what left isn’t asked for', async () => {
    const m = manual()
    const t = createThumbLoader(m.fetchOne, { concurrency: 2 })
    t.show(['1', '2', '3', '4', '5', '6'])
    expect(m.started).toEqual(['1', '2'])
    // Scrolled on: 5 and 6 are in view now, 7 and 8 just below; 4 just above
    t.show(['5', '6', '7', '8', '4'])
    await m.settle('1')
    await m.settle('2')
    expect(m.started).toEqual(['1', '2', '5', '6'])
    for (const p of ['5', '6', '7', '8', '4']) await m.settle(p)
    expect(m.started).toEqual(['1', '2', '5', '6', '7', '8', '4'])
    expect(t.stats()).toEqual({ inFlight: 0, queued: 0, kept: 7 })
    // Nothing in view at the end: only so many are kept
    t.show([])
    t.trim()
    expect(t.stats().kept).toBe(0)
  })

  it('show again and again, as while scrolling, asks for each once', async () => {
    const m = manual()
    const t = createThumbLoader(m.fetchOne, { concurrency: 3 })
    for (let top = 0; top < 20; top++) {
      t.show(Array.from({ length: 6 }, (_, i) => `${top + i}`))
      for (const p of [...m.pending.keys()]) await m.settle(p)
    }
    expect(new Set(m.started).size).toBe(m.started.length)
  })
})
