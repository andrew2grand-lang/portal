/* On macOS the end-to-end test gets into the page through src-tauri/src/e2e_remote.rs. Whoever
   gets in there can do all the window can, so no Ithmo that anybody downloads may have it: this
   holds the build files and the code to that (Mission 11 §1.1). */
import { readdirSync, readFileSync } from 'node:fs'
import { describe, expect, it } from 'vitest'

const read = (f) => readFileSync(f, 'utf8')
/** Only the code: what a comment says doesn't count */
const code = (f) => read(f).replace(/^ *\/\/.*\n/gm, '')
const lib = code('src-tauri/src/lib.rs')
const remote = code('src-tauri/src/e2e_remote.rs')

describe('the end-to-end test’s way into the page', () => {
  it('is a feature that’s off', () => {
    const features = read('src-tauri/Cargo.toml').match(/^\[features\]\n((?:(?!\[).*\n)*)/m)?.[1] ?? ''
    expect(features).toMatch(/^e2e-remote = \[\]$/m)
    expect(features).not.toMatch(/^default\b/m)
  })

  it('is named by no workflow but the end-to-end test’s, and by nothing else that builds', () => {
    const workflows = readdirSync('.github/workflows').filter((f) => f !== 'e2e.yml')
    expect(workflows).toEqual(expect.arrayContaining(['build.yml', 'release.yml']))
    const configs = readdirSync('src-tauri').filter((f) => f.endsWith('.json'))
    for (const f of [...workflows.map((w) => `.github/workflows/${w}`), ...configs.map((c) => `src-tauri/${c}`), 'package.json'])
      expect(read(f), f).not.toMatch(/e2e[-_]remote|all-features/i)
  })

  it('doesn’t compile into a release build', () => {
    expect(lib).toMatch(/#\[cfg\(all\(feature = "e2e-remote", not\(debug_assertions\)\)\)\]\ncompile_error!\(/)
  })

  it('is compiled and started only with the feature, on macOS', () => {
    const gate = '#[cfg(all(feature = "e2e-remote", target_os = "macos"))]'
    expect(lib.match(/e2e_remote/g)).toHaveLength(2)
    expect(lib).toContain(`${gate}\nmod e2e_remote;`)
    expect(lib.replace(/\n +/g, '\n')).toContain(`${gate}\ne2e_remote::start(app.handle());`)
  })

  it('opens nothing unless GitHub made the build and the test asks for it', () => {
    const start = remote.slice(remote.indexOf('pub fn start('))
    const refuses = start.search(/if !crate::login_item::available\(\) \|\| std::env::var_os\("ITHMO_E2E_REMOTE"\)\.is_none\(\) \{\s*return;/)
    expect(refuses).toBeGreaterThan(-1)
    expect(refuses).toBeLessThan(start.indexOf('TcpListener::bind'))
  })

  it('listens on this computer only, and is no command the page could call', () => {
    expect(remote.match(/bind\([^)]*\)/g)).toEqual(['bind((Ipv4Addr::LOCALHOST, 0)'])
    expect(remote).not.toContain('tauri::command')
  })
})
