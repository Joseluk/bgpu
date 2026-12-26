// node tools/web.mjs DIR [page.html] [seconds]: serves DIR, opens the page in a headless Chrome of its own, prints what it says and saves
// what it sends. CHROME says where Chrome is.
import { createServer } from 'node:http'
import { spawn } from 'node:child_process'
import { readFile, writeFile, mkdtemp, rm } from 'node:fs/promises'
import { join, extname, basename, resolve, sep } from 'node:path'
import { tmpdir } from 'node:os'
const dir = resolve(process.argv[2]), page = process.argv[3] ?? 'index.html', limit = Number(process.argv[4] ?? 40)
const types = { '.html': 'text/html', '.js': 'text/javascript', '.mjs': 'text/javascript', '.wasm': 'application/wasm', '.wgsl': 'text/plain', '.png': 'image/png' }
let done; const end = new Promise(r => (done = r))
const server = createServer(async (q, r) => {
  // Shared memory needs both of these.
  const head = { 'Cross-Origin-Opener-Policy': 'same-origin', 'Cross-Origin-Embedder-Policy': 'require-corp', 'Cache-Control': 'no-store' }
  const path = new URL(q.url, 'http://x').pathname
  if (q.method === 'POST') {
    const parts = []; for await (const c of q) parts.push(c)
    const body = Buffer.concat(parts)
    r.writeHead(204, head).end()
    if (path === '/log') console.log(body.toString())
    else if (path === '/done') done(Number(body.toString()))
    else if (path.startsWith('/save/')) { await writeFile(join(dir, basename(path)), body); console.log('saved', basename(path), body.length) }
    return
  }
  const file = resolve(join(dir, path))
  if (!file.startsWith(dir + sep)) return r.writeHead(403, head).end()
  try { const data = await readFile(file); r.writeHead(200, { ...head, 'Content-Type': types[extname(file)] ?? 'application/octet-stream' }).end(data) } catch { r.writeHead(404, head).end() }
}).listen(0, '127.0.0.1', async () => {
  const profile = await mkdtemp(join(tmpdir(), 'bgpu-web-'))
  const chrome = spawn(process.env.CHROME ?? 'C:/Program Files/Google/Chrome/Application/chrome.exe', ['--headless=new', '--no-first-run', '--disable-sync', '--no-default-browser-check',
    `--user-data-dir=${profile}`, '--window-size=900,700', ...(process.env.CHROME_FLAGS?.split(' ') ?? []), `http://127.0.0.1:${server.address().port}/${page}`], { stdio: 'ignore' })
  const timer = setTimeout(() => { console.log(`nothing after ${limit} s`); done(1) }, limit * 1000)
  const code = await end
  clearTimeout(timer); chrome.kill(); server.close(); server.closeAllConnections()
  await new Promise(r => { chrome.exitCode !== null ? r() : chrome.on('exit', r); setTimeout(r, 3000) })
  await rm(profile, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 }).catch(() => {})
  process.exit(code)
})
