/* The files that are sent: made here, and compared byte by byte where they arrive. */
import { execFileSync } from 'node:child_process'
import { createHash, randomBytes } from 'node:crypto'
import { closeSync, existsSync, ftruncateSync, mkdirSync, openSync, readdirSync, readFileSync, statSync, writeFileSync, writeSync } from 'node:fs'
import { basename, dirname, join } from 'node:path'

const MB = 1024 * 1024

export class Files {
  constructor(root, ledger) {
    this.root = root
    this.ledger = ledger
    // (what Ithmo itself calls a text that's too big for the clipboard)
    ledger.calls('<item>', ['Clipboard text.txt'])
    mkdirSync(root, { recursive: true })
  }

  #named(name) {
    // (its name is on screen: the books call it <item>)
    this.ledger.calls('<item>', [basename(name)])
    return join(this.root, name)
  }

  /** A file of this many bytes, unlike any other */
  file(name, bytes = 2000) {
    const path = this.#named(name)
    write(path, bytes)
    return path
  }

  /** `{ 'plan.txt': 100, 'photos/one.jpg': 5000 }` */
  folder(name, what) {
    const path = this.#named(name)
    for (const [file, bytes] of Object.entries(what)) write(join(path, file), bytes)
    return path
  }

  /** A file that's huge and takes no room: nobody has space for it */
  huge(name, bytes) {
    const path = this.#named(name)
    writeFileSync(path, '')
    if (process.platform === 'win32') execFileSync('fsutil', ['sparse', 'setflag', path])
    this.resize(path, bytes)
    return path
  }
  resize(path, bytes) {
    const f = openSync(path, 'r+')
    ftruncateSync(f, bytes)
    closeSync(f)
  }
}

function write(path, bytes) {
  mkdirSync(dirname(path), { recursive: true })
  const f = openSync(path, 'w')
  const block = randomBytes(Math.min(bytes, MB))
  for (let at = 0; at < bytes; at += block.length) {
    // (no two blocks alike, or a transfer that mixes them up would go unnoticed)
    if (block.length >= 8) block.writeBigUInt64LE(BigInt(at))
    writeSync(f, block, 0, Math.min(block.length, bytes - at))
  }
  closeSync(f)
}

/** What's in a file or a folder, to compare: every file in it by its name and contents. What the
    system puts into folders by itself doesn't count. */
export function holds(path) {
  if (!existsSync(path)) return null
  if (!statSync(path).isDirectory()) return createHash('sha256').update(readFileSync(path)).digest('hex')
  const inside = readdirSync(path)
    .filter((n) => !['.DS_Store', 'Thumbs.db', 'desktop.ini'].includes(n))
    .sort()
  return Object.fromEntries(inside.map((n) => [n, holds(join(path, n))]))
}

/** Arrived whole? */
export const same = (a, b) => {
  const [left, right] = [holds(a), holds(b)]
  return left !== null && JSON.stringify(left) === JSON.stringify(right)
}
