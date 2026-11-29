// Renders the tray and menu-bar icons from the brand kit's tray mark
// (brand/04-tray, the mark with wider gaps for tiny sizes) with the installed
// Chrome, into src-tauri/icons/tray/. The app icon comes from
// brand/05-app-icon/app-icon-dark.svg: `npx tauri icon brand/05-app-icon/app-icon-dark.svg -o src-tauri/icons`.
//
// macOS: black on transparent, used as a template image (macOS recolours it
// for light and dark menu bars); 44 px, shown 18 pt tall.
// Windows: black for a light taskbar, white for a dark one, at 16, 24 and 32 px
// (100 %, 150 %, 200 %). The mark is drawn on whole pixels (`mark`), so it
// stays crisp.
// "-alert": a dot at the top right (files are waiting).
//
// Usage: node scripts/render-icons.mjs
import { chromium } from 'playwright'
import { mkdirSync, writeFileSync } from 'node:fs'

/** The tray mark (brand/04-tray: squares of 264, gaps of 70) built in whole
    pixels: squares of `k`, gaps of `g`, so every straight edge is crisp. */
function mark(k, g) {
  const a = (x, y) => `A${k},${k} 0 0 1 ${x},${y}`
  const c = k + g
  return [
    `M0,0H${k}V${k}${a(0, 0)}Z`,
    `M${c},${k}${a(c + k, 0)}V${k}Z`,
    `M0,${c}H${k}${a(0, c + k)}Z`,
    `M0,${2 * c}${a(k, 2 * c + k)}H0Z`,
    `M${c},${c}${a(c + k, c + k)}V${2 * c + k}H${c}Z`,
  ].join(' ')
}
const OUT = 'src-tauri/icons/tray'

function svg(size, k, g, x, y, colour, alert) {
  const dot = alert ? { cx: size - size * 0.19, cy: size * 0.19, r: size * 0.15, gap: size * 0.1 } : null
  const mask = dot
    ? `<defs><mask id="m" maskUnits="userSpaceOnUse" x="0" y="0" width="${size}" height="${size}"><rect width="${size}" height="${size}" fill="#fff"/><circle cx="${dot.cx}" cy="${dot.cy}" r="${dot.r + dot.gap}" fill="#000"/></mask></defs>`
    : ''
  const path = `<path fill="${colour}" transform="translate(${x},${y})" d="${mark(k, g)}"/>`
  return `<svg xmlns="http://www.w3.org/2000/svg" width="${size}" height="${size}" viewBox="0 0 ${size} ${size}">${mask}${
    dot ? `<g mask="url(#m)">${path}</g><circle cx="${dot.cx}" cy="${dot.cy}" r="${dot.r}" fill="${colour}"/>` : path
  }</svg>`
}

const jobs = []
/** Square size → [k, g]: the mark is 2k+g wide and 3k+2g tall */
const GRID = { 16: [4, 1], 24: [6, 2], 32: [8, 2], 44: [9, 2] }
const place = (size) => {
  const [k, g] = GRID[size]
  return [k, g, Math.floor((size - (2 * k + g)) / 2), Math.floor((size - (3 * k + 2 * g)) / 2)]
}
// macOS: a 44 px square (shown 18 pt tall: the mark is about 13 pt)
for (const alert of [false, true]) jobs.push([`mac${alert ? '-alert' : ''}`, 44, svg(44, ...place(44), '#000', alert)])
// Windows: 16, 24 and 32 px, black for a light taskbar, white for a dark one
for (const size of [16, 24, 32]) {
  for (const [tone, colour] of [['black', '#000'], ['white', '#fff']]) {
    for (const alert of [false, true]) {
      jobs.push([`win-${tone}${alert ? '-alert' : ''}-${size}`, size, svg(size, ...place(size), colour, alert)])
    }
  }
}

mkdirSync(OUT, { recursive: true })
const browser = await chromium.launch({ channel: 'chrome' })
for (const [name, size, text] of jobs) {
  writeFileSync(`${OUT}/${name}.svg`, text)
  const page = await browser.newPage({ viewport: { width: size, height: size }, deviceScaleFactor: 1 })
  await page.setContent(`<html><body style="margin:0;background:transparent">${text}</body></html>`)
  await page.screenshot({ path: `${OUT}/${name}.png`, omitBackground: true, clip: { x: 0, y: 0, width: size, height: size } })
  await page.close()
  console.log('rendered', `${OUT}/${name}.png`)
}
await browser.close()
