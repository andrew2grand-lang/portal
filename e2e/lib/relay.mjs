/* The network between the two computers: a small proxy on loopback. It can be slowed down (to
   press keys in the middle of a transfer), and cut. */
import { once } from 'node:events'
import { connect, createServer } from 'node:net'
import { sleep } from './wait.mjs'

export async function relay() {
  const pairs = new Set()
  const line = {
    /** Where the second computer listens (it isn't known until it runs) */
    to: 0,
    /** Bytes a second, both ways together */
    rate: Infinity,
    down: false,
    /** How often somebody called (also while it's down) */
    calls: 0,
    /** What has come by, both ways: how many pieces, and how many bytes in all */
    pieces: 0,
    bytes: 0,
  }
  let free = 0
  const allowed = async (bytes) => {
    if (line.rate === Infinity) return
    const now = performance.now()
    free = Math.max(free, now) + (bytes / line.rate) * 1000
    if (free - now > 2) await sleep(free - now)
  }
  /** There's room again on that side (or nobody there any more) */
  const room = async (to) => {
    const settled = new AbortController()
    const { signal } = settled
    await Promise.race([once(to, 'drain', { signal }), once(to, 'close', { signal })]).finally(() => settled.abort())
  }
  const carry = async (from, to) => {
    for await (const chunk of from) {
      line.pieces++
      line.bytes += chunk.length
      await allowed(chunk.length)
      if (to.destroyed) return
      if (!to.write(chunk)) await room(to)
    }
    to.end()
  }
  const server = createServer({ allowHalfOpen: true }, (near) => {
    line.calls++
    const far = connect({ port: line.to, host: '127.0.0.1', allowHalfOpen: true })
    const pair = [near, far]
    const end = () => {
      pairs.delete(pair)
      for (const s of pair) s.destroy()
    }
    for (const s of pair) s.setNoDelay(true).on('error', end)
    if (line.down) return end()
    pairs.add(pair)
    Promise.all([carry(near, far), carry(far, near)]).then(end, end)
  })
  server.listen(0, '127.0.0.1')
  await once(server, 'listening')
  return Object.assign(line, {
    port: server.address().port,
    /** As when the Wi-Fi is switched off: what's open breaks, nothing new gets through */
    cut() {
      line.down = true
      for (const pair of pairs) for (const s of pair) s.destroy()
    },
    heal() {
      line.down = false
    },
    close() {
      line.cut()
      server.close()
    },
  })
}
