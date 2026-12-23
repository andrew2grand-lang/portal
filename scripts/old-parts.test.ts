// Mission 11 §1.6: parts that were replaced stay gone. The owner chose a Wi-Fi symbol of our own, and
// met the old one again in Help a mission later: nothing had looked.
import { readdirSync, readFileSync, statSync } from 'node:fs'
import { join } from 'node:path'
import { describe, expect, it } from 'vitest'

const root = join(import.meta.dirname, '..')

/** Every text file under a path of the repo */
function files(path: string): string[] {
  if (statSync(join(root, path)).isDirectory()) return readdirSync(join(root, path)).flatMap((n) => files(join(path, n)))
  return /\.(ts|tsx)$/.test(path) ? [path] : []
}

describe('parts that were replaced', () => {
  it('the Wi-Fi symbol is ours (components/WifiIcon), never the icon set’s', () => {
    const found = files('src').flatMap((f) =>
      [...readFileSync(join(root, f), 'utf8').matchAll(/import\s*\{([^}]*)\}\s*from\s*'@phosphor-icons\/react'/g)].flatMap(([, names]) =>
        names.split(',').map((n) => n.trim()).filter((n) => /^Wifi/.test(n)).map((n) => `${f}: ${n}`),
      ),
    )
    expect(found).toEqual([])
  })
})
