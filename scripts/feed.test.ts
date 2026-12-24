// Mission 11 §12.6: which systems Ithmo runs on is one number, the one the Mac app is built with. The
// update feed, the README and the release page say it too, so none of them can promise something else.
import { readFileSync } from 'node:fs'
import { describe, expect, it } from 'vitest'
import { feedFor, oldestMac, runsOn } from './feed.mjs'

const config = JSON.parse(readFileSync('src-tauri/tauri.conf.json', 'utf8'))
const build = {
  version: '0.7.0',
  notes: 'Faster.',
  date: new Date('2027-01-02T03:04:05.678Z'),
  mac: { signature: 'm', url: 'https://example.invalid/m' },
  win: { signature: 'w', url: 'https://example.invalid/w' },
}

describe('what Ithmo runs on', () => {
  it('macOS 14 is the oldest (the owner, 22 Dec 2026)', () => {
    expect(config.bundle.macOS.minimumSystemVersion).toBe('14.0')
    expect(oldestMac(config)).toBe('14')
  })

  it('the README and the release page say so', () => {
    const readme = readFileSync('README.md', 'utf8')
    expect(readme).toContain(`macOS ${oldestMac(config)} Sonoma and later`)
    expect(readme).not.toContain('Big Sur')
    expect(runsOn(config)).toContain(`macOS ${oldestMac(config)} or later`)
    expect(runsOn(config)).toMatch(/Windows 10 or 11/)
  })

  it('nothing else sets a number of its own, and the build is checked for this one', () => {
    const files = ['build', 'check', 'e2e', 'release', 'ui'].map((f) => `.github/workflows/${f}.yml`)
    for (const f of [...files, 'src-tauri/tauri.macos.conf.json', 'src-tauri/Info.plist']) {
      expect(readFileSync(f, 'utf8'), f).not.toMatch(/MACOSX_DEPLOYMENT_TARGET|"minimumSystemVersion"|<key>LSMinimumSystemVersion/)
    }
    const build = readFileSync('.github/workflows/build.yml', 'utf8')
    const least = config.bundle.macOS.minimumSystemVersion
    expect(build).toContain(`Print :LSMinimumSystemVersion' "$APP/Contents/Info.plist")" = "${least}"`)
    expect(build).toContain(`test "$built" = "${least}"`)
  })
})

describe('the update feed', () => {
  const feed = feedFor(build, config)

  it('says which macOS the update needs, from the build’s own number', () => {
    expect(feed.needs).toEqual({ macos: '14.0' })
    const later = { ...config, bundle: { ...config.bundle, macOS: { minimumSystemVersion: '15.2' } } }
    expect(feedFor(build, later).needs).toEqual({ macos: '15.2' })
  })

  it('never goes out without it', () => {
    expect(() => feedFor(build, { bundle: { macOS: {} } })).toThrow(/minimumSystemVersion/)
  })

  it('is otherwise what installed copies have always read', () => {
    expect(feed).toMatchObject({ version: '0.7.0', notes: 'Faster.', pub_date: '2027-01-02T03:04:05Z' })
    expect(Object.keys(feed.platforms).sort()).toEqual(['darwin-aarch64', 'darwin-aarch64-app', 'darwin-x86_64', 'darwin-x86_64-app', 'windows-x86_64', 'windows-x86_64-nsis'])
    expect(feed.platforms['darwin-x86_64-app']).toEqual(build.mac)
    expect(feed.platforms['windows-x86_64']).toEqual(build.win)
  })
})
