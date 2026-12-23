import { mkdtempSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { afterEach, expect, it } from 'vitest'
import { Peer } from './peer.mjs'

/** Something that talks as examples/peer.rs does, without a core behind it */
const PRETEND = `
process.stdin.setEncoding('utf8')
const say = (o) => process.stdout.write('@ ' + JSON.stringify(o) + '\\n')
process.stdout.write('ready: a line for people\\n')
say({ event: 'ready', name: 'Studio', id: 'x', port: process.pid, args: process.argv.slice(2) })
let n = 0
process.stdin.on('data', (all) => { for (const line of all.split('\\n').filter(Boolean)) {
  n++
  say({ event: 'transfer', phase: 'before' })
  if (line === 'quit') process.exit(0)
  if (line === 'nonsense') { say({ answer: line, n, ok: false, why: 'nobody knows that order' }); continue }
  say({ answer: line, n, ok: true })
  say({ event: 'transfer', phase: 'after' })
} })
`
let peer
afterEach(() => peer?.quit())
const start = async () => {
  const file = join(mkdtempSync(join(tmpdir(), 'peer-')), 'pretend.cjs')
  writeFileSync(file, PRETEND)
  peer = new Peer(process.execPath, [file])
  peer.port = (await peer.event('ready')).port
  peer.line = { to: peer.port }
}

it('goes on from the answer: what comes right behind it isn’t missed, what came before is over', async () => {
  await start()
  await peer.order('accept')
  expect((await peer.event('transfer', undefined, 1000)).phase).toBe('after')
})

it('starts anew with other options, and nothing it said before counts', async () => {
  await start()
  const before = peer.port
  await peer.order('accept')
  await peer.anew('--app', '9.9.9')
  expect(peer.port).not.toBe(before)
  expect(peer.line.to).toBe(peer.port)
  expect(peer.events.at(-1).args).toEqual(['--app', '9.9.9'])
  await peer.order('accept')
  expect((await peer.event('transfer', undefined, 1000)).phase).toBe('after')
})

it('says why an order couldn’t be done', async () => {
  await start()
  await expect(peer.order('nonsense')).rejects.toThrow('nobody knows that order')
})

it('waiting in vain, it says what happened last instead', async () => {
  await start()
  await peer.order('accept')
  await expect(peer.event('transfer', (e) => e.phase === 'never', 300)).rejects.toThrow('the last one was: phase after')
  await expect(peer.event('pairing', undefined, 300)).rejects.toThrow('says: pairing')
})

it('knows whether it’s running', async () => {
  await start()
  expect(peer.running).toBe(true)
  await peer.quit()
  expect(peer.running).toBe(false)
  await peer.anew()
  expect(peer.running).toBe(true)
})
