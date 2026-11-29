// The title bar's two brand variants (Mission 07, owner's addition), for the
// owner to choose: each variant on the Mac and on Windows, at the minimum and
// the default window, on 1× and 2× screens, plus the brand itself enlarged
// (does the star read as a star?). Also checks that the brand never touches
// the traffic lights, the Windows caption buttons or the Settings key.
//   node scripts/titlebar-shots.mjs [http://localhost:5180/]
import { mkdirSync } from 'node:fs'
import { chromium } from 'playwright'

const base = process.argv[2] ?? 'http://localhost:5180/'
const out = 'docs/screens/m07/titlebar'
mkdirSync(out, { recursive: true })
const browser = await chromium.launch({ channel: 'chrome' })
let problems = 0
for (const brand of ['lockup', 'mark'])
  for (const os of ['mac', 'win'])
    for (const [size, w, h] of [['min', 420, 560], ['default', 552, 780]])
      for (const dpr of [1, 2]) {
        const page = await browser.newPage({ viewport: { width: w, height: h }, deviceScaleFactor: dpr })
        await page.goto(`${base}?mock=online&os=${os}&still=1&brand=${brand}`)
        await page.locator('main').waitFor()
        await page.waitForTimeout(900)
        await page.mouse.move(0, h - 1)
        const name = `${brand}-${os}-${size}-${dpr}x`
        await page.screenshot({ path: `${out}/${name}.png` })
        // What the brand must keep clear of
        const hits = await page.evaluate(() => {
          const b = document.querySelector('[data-brand]')?.getBoundingClientRect()
          if (!b) return ['no brand on screen']
          const bar = document.querySelector('header')
          const others = [...(bar?.querySelectorAll('button, [class*="traffic"]') ?? [])]
          return others
            .map((o) => [o, o.getBoundingClientRect()])
            .filter(([, r]) => r.width && !(r.right <= b.left || r.left >= b.right || r.bottom <= b.top || r.top >= b.bottom))
            .map(([o]) => o.getAttribute('aria-label') ?? o.className)
        })
        if (hits.length) {
          problems++
          console.log(`✗ ${name}: the brand touches ${hits.join(', ')}`)
        }
        // The brand alone, enlarged 8× with no smoothing: the star at its real pixels
        if (size === 'min') {
          const r = await page.locator('[data-brand]').boundingBox()
          const clip = { x: Math.floor(r.x) - 2, y: Math.floor(r.y) - 2, width: Math.ceil(r.width) + 4, height: Math.ceil(r.height) + 4 }
          const png = await page.screenshot({ clip })
          const zoom = await browser.newPage({ viewport: { width: clip.width * 8 * dpr, height: clip.height * 8 * dpr } })
          await zoom.setContent(
            `<body style="margin:0;background:#fff"><img src="data:image/png;base64,${png.toString('base64')}" style="width:${clip.width * 8 * dpr}px;image-rendering:pixelated;display:block"></body>`,
          )
          await zoom.screenshot({ path: `${out}/${brand}-${os}-brand-${dpr}x-zoom.png` })
          await zoom.close()
        }
        await page.close()
      }
await browser.close()
console.log(problems ? `${problems} with problems` : 'the brand clears every control, both variants, Mac and Windows, 1× and 2×')
process.exit(problems ? 1 : 0)
