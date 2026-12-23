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
say({ event: 'ready', name: 'Studio', id: 'x', port: 1 })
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
  await peer.event('ready')
}

it('goes on from the answer: what comes right behind it isn’t missed, what came before is over', async () => {
  await start()
  await peer.order('accept')
  expect((await peer.event('transfer', undefined, 1000)).phase).toBe('after')
})

it('says why an order couldn’t be done', async () => {
  await start()
  await expect(peer.order('nonsense')).rejects.toThrow('nobody knows that order')
})
