/* The files that are sent: made here, and compared byte by byte where they arrive. */
import { execFileSync } from 'node:child_process'
import { createHash, randomBytes } from 'node:crypto'
import { closeSync, existsSync, ftruncateSync, mkdirSync, openSync, readdirSync, readFileSync, statSync, writeFileSync, writeSync } from 'node:fs'
import { basename, dirname, join } from 'node:path'
import { crc32, deflateSync } from 'node:zlib'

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

  /** A picture that every program can show, a PNG or a JPEG by its name; none like another (a picture
      that came from there is never sent back, so it has to be one that's new) */
  picture(name) {
    const path = this.#named(name)
    mkdirSync(dirname(path), { recursive: true })
    writeFileSync(path, /\.jpe?g$/i.test(name) ? jpeg() : png(48, 32))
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

/** A PNG of this size, in colours that nobody else has */
function png(width, height) {
  const row = () => Buffer.concat([Buffer.from([0]), randomBytes(width * 3)])
  const chunk = (type, data) => {
    const body = Buffer.concat([Buffer.from(type, 'latin1'), data])
    const [size, sum] = [Buffer.alloc(4), Buffer.alloc(4)]
    size.writeUInt32BE(data.length)
    sum.writeUInt32BE(crc32(body))
    return Buffer.concat([size, body, sum])
  }
  const head = Buffer.from([0, 0, 0, 0, 0, 0, 0, 0, 8, 2, 0, 0, 0])
  head.writeUInt32BE(width, 0)
  head.writeUInt32BE(height, 4)
  const lines = Buffer.concat(Array.from({ length: height }, row))
  return Buffer.concat([Buffer.from('\x89PNG\r\n\x1a\n', 'latin1'), chunk('IHDR', head), chunk('IDAT', deflateSync(lines)), chunk('IEND', Buffer.alloc(0))])
}

/** Its colours are as strong as the first number of its first table says: another one each time */
let strength = 8
function jpeg() {
  const all = Buffer.from(JPEG, 'base64')
  all[all.indexOf(Buffer.from([0xff, 0xdb])) + 5] = strength++
  return all
}

/** 24 by 16, made on a Mac (Node writes no JPEG by itself) */
const JPEG =
  '/9j/4AAQSkZJRgABAQAASABIAAD/wAARCAAQABgDASIAAhEBAxEB/8QAHwAAAQUBAQEBAQEAAAAAAAAAAAECAwQFBgcICQoL/8QAtRAAAgEDAwIEAwUFBAQAAAF9AQIDAA' +
  'QRBRIhMUEGE1FhByJxFDKBkaEII0KxwRVS0fAkM2JyggkKFhcYGRolJicoKSo0NTY3ODk6Q0RFRkdISUpTVFVWV1hZWmNkZWZnaGlqc3R1dnd4eXqDhIWGh4iJipKTlJWW' +
  'l5iZmqKjpKWmp6ipqrKztLW2t7i5usLDxMXGx8jJytLT1NXW19jZ2uHi4+Tl5ufo6erx8vP09fb3+Pn6/8QAHwEAAwEBAQEBAQEBAQAAAAAAAAECAwQFBgcICQoL/8QAtR' +
  'EAAgECBAQDBAcFBAQAAQJ3AAECAxEEBSExBhJBUQdhcRMiMoEIFEKRobHBCSMzUvAVYnLRChYkNOEl8RcYGRomJygpKjU2Nzg5OkNERUZHSElKU1RVVldYWVpjZGVmZ2hp' +
  'anN0dXZ3eHl6goOEhYaHiImKkpOUlZaXmJmaoqOkpaanqKmqsrO0tba3uLm6wsPExcbHyMnK0tPU1dbX2Nna4uPk5ebn6Onq8vP09fb3+Pn6/9sAQwAJCQkJCQkQCQkQFh' +
  'AQEBYeFhYWFh4mHh4eHh4mLiYmJiYmJi4uLi4uLi4uNzc3Nzc3QEBAQEBISEhISEhISEhI/9sAQwELDAwSERIfEREfSzMqM0tLS0tLS0tLS0tLS0tLS0tLS0tLS0tLS0tL' +
  'S0tLS0tLS0tLS0tLS0tLS0tLS0tLS0tL/90ABAAC/9oADAMBAAIRAxEAPwDzuHTfatWHTfauqh032rVh032qKuP8zjwGZ7anLQ6b7VZ/s32rtYdN9qs/2b7V50sfrufY0c' +
  'z91an/2Q=='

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

/** The names in a folder, without what the system puts there by itself */
const inside = (folder) => (existsSync(folder) ? readdirSync(folder).filter((n) => !['.DS_Store', 'Thumbs.db', 'desktop.ini'].includes(n)) : []).sort()

/** What's in a file or a folder, to compare: every file in it by its name and contents */
export function holds(path) {
  if (!existsSync(path)) return null
  if (!statSync(path).isDirectory()) return createHash('sha256').update(readFileSync(path)).digest('hex')
  return Object.fromEntries(inside(path).map((n) => [n, holds(join(path, n))]))
}

/** Looks into a folder now; what comes back says later what's new there (what's hidden, too) */
export function whatsNew(folder) {
  const before = inside(folder)
  return () => inside(folder).filter((n) => !before.includes(n))
}

/** Arrived whole? */
export const same = (a, b) => {
  const [left, right] = [holds(a), holds(b)]
  return left !== null && JSON.stringify(left) === JSON.stringify(right)
}
