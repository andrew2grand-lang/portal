// Serve the built site (dist/) as a static host would: brotli or gzip, and
// hashed assets cached for a year. For measuring size and Lighthouse
// (`vite preview` sends everything uncompressed).
//   node scripts/serve.mjs [--port=5192]
import { createServer } from 'node:http'
import { existsSync, readFileSync, statSync } from 'node:fs'
import { extname, join, normalize } from 'node:path'
import { brotliCompressSync, constants, gzipSync } from 'node:zlib'

const port = Number(process.argv.find((a) => a.startsWith('--port='))?.slice(7) ?? 5192)
const root = new URL('../dist/', import.meta.url).pathname
const TYPES = { '.html': 'text/html; charset=utf-8', '.js': 'text/javascript', '.css': 'text/css', '.svg': 'image/svg+xml', '.woff2': 'font/woff2', '.json': 'application/json', '.png': 'image/png' }
const packed = new Map()

createServer((req, res) => {
  let path = normalize(decodeURIComponent(new URL(req.url, 'http://x').pathname)).replace(/^(\.\.[/\\])+/, '')
  let file = join(root, path)
  if (existsSync(file) && statSync(file).isDirectory()) file = join(file, 'index.html')
  if (!existsSync(file)) {
    res.writeHead(404, { 'content-type': 'text/plain' }).end('Not found')
    return
  }
  const type = TYPES[extname(file)] ?? 'application/octet-stream'
  const accept = String(req.headers['accept-encoding'] ?? '')
  const enc = type.startsWith('font/') || type.startsWith('image/png') ? null : accept.includes('br') ? 'br' : accept.includes('gzip') ? 'gzip' : null
  const key = `${file}:${statSync(file).mtimeMs}:${enc}`
  if (!packed.has(key)) {
    const raw = readFileSync(file)
    packed.set(key, enc === 'br' ? brotliCompressSync(raw, { params: { [constants.BROTLI_PARAM_QUALITY]: 11 } }) : enc === 'gzip' ? gzipSync(raw, { level: 9 }) : raw)
  }
  const body = packed.get(key)
  res.writeHead(200, {
    'content-type': type,
    'content-length': body.length,
    'cache-control': path.startsWith('/assets/') ? 'public, max-age=31536000, immutable' : 'no-cache',
    vary: 'accept-encoding',
    ...(enc ? { 'content-encoding': enc } : {}),
  })
  res.end(req.method === 'HEAD' ? undefined : body)
}).listen(port, () => console.log(`Built site, compressed: http://localhost:${port}/`))
