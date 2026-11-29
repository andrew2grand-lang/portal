// Mission 07 §1.5: the app is Ithmo. Fails if "SeamDrop" (any case) appears
// in anything that ships: the window's source, the Rust crates' source, the
// Tauri and installer configs. History docs aren't scanned; the few lines that
// must still name the old app are listed below, each with its reason.
import { readdirSync, readFileSync, statSync } from 'node:fs'
import { join, relative } from 'node:path'
import { describe, expect, it } from 'vitest'

const root = join(import.meta.dirname, '..')

/** Folders and files that ship (or configure what ships). */
const SHIPPED = [
  'src',
  'public',
  'index.html',
  'package.json',
  'crates/portal-core/src',
  'crates/portal-core/build.rs',
  'crates/portal-core/Cargo.toml',
  'crates/portal-sys/src',
  'crates/portal-sys/Cargo.toml',
  'crates/portal-scan/src',
  'crates/portal-scan/build.rs',
  'crates/portal-scan/Cargo.toml',
  'src-tauri/src',
  'src-tauri/build.rs',
  'src-tauri/Cargo.toml',
  'src-tauri/tauri.conf.json',
  'src-tauri/tauri.macos.conf.json',
  'src-tauri/tauri.windows.conf.json',
  'src-tauri/Info.plist',
  'src-tauri/capabilities',
  'src-tauri/windows',
]

/** Never scanned: the old look, kept unchanged on purpose (CLAUDE.md). */
const FROZEN = ['src/styles/legacy']

/** [file, text on the line]: the only places the old name may stay. */
const ALLOWED: [string, string][] = [
  // Protocol and format ids are independent of the product name (consts.rs)
  ['crates/portal-core/src/pairing.rs', 'b"SeamDrop pairing v1"'],
  ['crates/portal-core/src/pairing.rs', '(salt "SeamDrop pairing v1", a'],
  ['crates/portal-core/src/shelf.rs', 'b"seamdrop-shelf-1"'],
  // History, in comments
  ['crates/portal-core/src/consts.rs', "2: SeamDrop, the app's earlier name"],
  ['src-tauri/src/lib.rs', 'nothing is brought over from SeamDrop or Portal'],
]

const TEXT = /\.(ts|tsx|js|mjs|css|html|json|rs|toml|plist|nsh|md|txt|svg)$/

function files(path: string): string[] {
  const abs = join(root, path)
  if (FROZEN.some((f) => path === f || path.startsWith(`${f}/`))) return []
  if (statSync(abs).isDirectory()) return readdirSync(abs).flatMap((n) => files(join(path, n)))
  return TEXT.test(path) ? [path] : []
}

describe('the old name', () => {
  it('appears nowhere in what ships, except the listed lines', () => {
    const found: string[] = []
    for (const file of SHIPPED.flatMap(files)) {
      readFileSync(join(root, file), 'utf8')
        .split('\n')
        .forEach((line, i) => {
          if (!/seamdrop/i.test(line)) return
          if (ALLOWED.some(([f, text]) => f === file && line.includes(text))) return
          found.push(`${relative(root, join(root, file))}:${i + 1}: ${line.trim()}`)
        })
    }
    expect(found).toEqual([])
  })

  it('the allowlist has no stale entries', () => {
    for (const [file, text] of ALLOWED) {
      expect(readFileSync(join(root, file), 'utf8').includes(text), `${file}: ${text}`).toBe(true)
    }
  })
})

// Mission 07, the owner's addition: the name is "Ithmo", with a capital I,
// everywhere the system or a sentence shows it. Lowercase "ithmo" is only
// the logo (the kit's SVG, never typed) and ids: domains, bundle ids, the
// service type, file and storage names.
describe('the name', () => {
  it('is Ithmo in the app, window and installer configs', () => {
    const conf = JSON.parse(readFileSync(join(root, 'src-tauri/tauri.conf.json'), 'utf8'))
    expect(conf.productName).toBe('Ithmo')
    for (const f of ['src-tauri/tauri.conf.json', 'src-tauri/tauri.macos.conf.json', 'src-tauri/tauri.windows.conf.json']) {
      for (const [, title] of readFileSync(join(root, f), 'utf8').matchAll(/"title":\s*"([^"]*)"/g)) expect(title, f).toBe('Ithmo')
    }
  })

  it('is never "ithmo" as a word in what ships', () => {
    // A word on its own: not part of an id like com.ithmo.desktop, ithmo.com,
    // _ithmo._tcp, ithmo-releases, ithmo.log, ithmo:fix-firewall, ITHMO_APP_NAME
    const word = /(^|[\s'"`>(])ithmo(?=[\s'"`<)!?;,]|\.(?!\w)|$)/
    // Where lowercase is right: the logo described, and names only tests use
    const allowed: [string, string][] = [
      ['src/brand.ts', 'the mark and "ithmo" with the star'],
      ['crates/portal-sys/src/clipboard/macos.rs', '"ithmo pasteboard test"'],
      ['crates/portal-sys/src/windows.rs', "'ithmo test block'"],
    ]
    const found: string[] = []
    for (const file of SHIPPED.flatMap(files)) {
      readFileSync(join(root, file), 'utf8')
        .split('\n')
        .forEach((line, i) => {
          if (!word.test(line)) return
          if (allowed.some(([f, text]) => f === file && line.includes(text))) return
          found.push(`${file}:${i + 1}: ${line.trim()}`)
        })
    }
    expect(found).toEqual([])
  })
})
