/* Mission 10 §1.1, the load-in glitch. At build time Tauri puts a nonce on every
   inline <style> in index.html and adds it to the CSP's `style-src`
   (tauri/src/manager/mod.rs, replace_csp_nonce: only when there is one), and a
   nonce makes the browser ignore 'unsafe-inline'. Motion's `popLayout` pins a
   leaving screen with a <style> it creates at run time; blocked, nothing is
   pinned and the old and new screens share the card's row, each at half width
   (the owner's frames, beta.3, which added exactly such a <style>).
   So index.html carries no inline <style> and no inline script: styles that must
   be there before the first paint live in a stylesheet (base.css). */
import { readFileSync } from 'node:fs'
import { describe, expect, it } from 'vitest'

const html = readFileSync('index.html', 'utf8')
  // comments may mention the tags
  .replace(/<!--[\s\S]*?-->/g, '')

describe('index.html and the CSP', () => {
  it('has no inline <style> element (Tauri would add a nonce and switch off unsafe-inline)', () => {
    expect(html).not.toMatch(/<style[\s>]/i)
  })

  it('has no inline <script> (same: its hash or nonce switches off unsafe-inline for scripts)', () => {
    const inline = [...html.matchAll(/<script\b([^>]*)>/gi)].filter(([, attrs]) => !/\bsrc=/.test(attrs))
    expect(inline).toEqual([])
  })

  it('the configured CSP still allows run-time styles', () => {
    const conf = JSON.parse(readFileSync('src-tauri/tauri.conf.json', 'utf8')) as { app: { security: { csp: string } } }
    expect(conf.app.security.csp).toMatch(/style-src[^;]*'unsafe-inline'/)
  })

  // the pre-paint ground that the removed <style> used to give: now in base.css
  it('the dark first paint lives in base.css', () => {
    const css = readFileSync('src/styles/base.css', 'utf8')
    expect(css).toMatch(/prefers-color-scheme:\s*dark[\s\S]*?data-theme=['"]?light['"]?[\s\S]*?background/)
  })
})
