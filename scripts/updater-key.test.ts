// The update key rotation (docs/RELEASING.md, "Rotating the update key").
// 0.6.0-beta.1 trusts key E63DFE9684E80FCB. The next beta is still signed
// with that key (so installed copies accept it) but trusts the new key,
// DB69BAFD0114E17E, which signs every update after it.
import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { describe, expect, it } from 'vitest'
import { keyId } from './updater-key.mjs'

const root = join(import.meta.dirname, '..')
const NEW_KEY = 'DB69BAFD0114E17E'
const OLD_KEY = 'E63DFE9684E80FCB'
/** 0.6.0-beta.1's published Mac update signature (public), made with the old key */
const BETA_1_MAC_SIG =
  'dW50cnVzdGVkIGNvbW1lbnQ6IHNpZ25hdHVyZSBmcm9tIHRhdXJpIHNlY3JldCBrZXkKUlVUTEQraUVsdjQ5NXRmZHdLUWFoNjNBMFhmcko1Z0g0MEJyK0RIUzlxNGFmRThKbzNETldlMUNOMkRjbzJGZ1RpOEtwSDBSMjdyOUhTSFNIemRFZ2FTT1h2SGFoSXB3QVFnPQp0cnVzdGVkIGNvbW1lbnQ6IHRpbWVzdGFtcDoxNzk1OTg3MTI5CWZpbGU6SXRobW8uYXBwLnRhci5negl2ZXJzaW9uOjAuNi4wLWJldGEuMQp6WVJVN2NVZ2FpUUFieFNnOUV5RkZ2ZVJGRXZId1pabENBOEdCZ0Frd05VTXRuLzIycXQ1anVtclJ0dGZwb2UwaklFN3VGbGZJZCtDVDBpNElUUGxBZz09Cg=='

describe('the update key', () => {
  it('the next release trusts the new key', () => {
    const conf = JSON.parse(readFileSync(join(root, 'src-tauri/tauri.conf.json'), 'utf8'))
    expect(keyId(conf.plugins.updater.pubkey)).toBe(NEW_KEY)
  })

  it('reads the key a signature was made with', () => {
    expect(keyId(BETA_1_MAC_SIG)).toBe(OLD_KEY)
  })

  it('refuses what is not a key or a signature', () => {
    expect(() => keyId('aGVsbG8=')).toThrow()
  })
})
