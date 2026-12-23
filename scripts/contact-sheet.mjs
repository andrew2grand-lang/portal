// Puts screenshots side by side in one picture, each with its name under it, for looking at many
// at once. A sheet is shrunk on screen, so thin edges don't show in it: open those on their own.
// Usage: node scripts/contact-sheet.mjs out.png 3 a.png b.png ...
// (whole sets of them: npm run shots -- --look, scripts/shots.mjs)
import { readFileSync } from 'node:fs'
import { pathToFileURL } from 'node:url'
import { chromium } from 'playwright'

const plain = (text) => text.replace(/&/g, '&amp;').replace(/</g, '&lt;')

/**
 * @param {import('playwright').Browser} browser
 * @param {string} out where the sheet goes
 * @param {{ pics: { file: string, name: string, wide?: number }[], cols: number, width?: number, scale?: number, title?: string }} sheet
 *   `width`: how wide a picture may be on it (px), and `wide`: how wide it was on screen (a small one
 *   isn't blown up); `scale` 2 keeps the detail of pictures taken at 2×
 */
export async function contactSheet(browser, out, { pics, cols, width = 552, scale = 1, title = '' }) {
  const figures = pics
    .map(({ file, name, wide = width }) => `<figure><img style="width:${Math.min(wide, width)}px" src="data:image/png;base64,${readFileSync(file).toString('base64')}"><figcaption>${plain(name)}</figcaption></figure>`)
    .join('')
  const page = await browser.newPage({ viewport: { width: 12 + cols * (width + 12), height: 400 }, deviceScaleFactor: scale })
  await page.setContent(`<html><body>${title ? `<h1>${plain(title)}</h1>` : ''}<main>${figures}</main>
<style>
body{margin:0;background:#777;color:#fff;font:600 20px/1.3 system-ui}
h1{margin:0;padding:12px 12px 0;font:inherit}
main{display:grid;grid-template-columns:repeat(${cols},${width}px);gap:12px;padding:12px;align-items:start}
figure{margin:0}
img{display:block}
figcaption{padding:4px 0 6px;overflow-wrap:anywhere}
</style></body></html>`)
  // (a picture in the page's own text is there at once, but is decoded a moment later)
  await page.evaluate(() => Promise.all([...document.images].map((i) => i.decode())))
  await page.screenshot({ path: out, fullPage: true })
  await page.close()
}

if (import.meta.url === pathToFileURL(process.argv[1]).href) {
  const [out, cols, ...files] = process.argv.slice(2)
  const browser = await chromium.launch({ channel: 'chrome' })
  await contactSheet(browser, out, { cols: Number(cols), pics: files.map((file) => ({ file, name: file.split('/').pop() })) })
  await browser.close()
}
