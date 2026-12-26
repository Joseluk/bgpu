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
    if (path === '/log') console.log(body.toString())
    else if (path === '/done') done(/^[012]$/.test(body.toString()) ? Number(body.toString()) : 1)
    else if (path.startsWith('/save/')) {
      try { await writeFile(join(dir, basename(path)), body); console.log('saved', basename(path), body.length) }
      catch (e) { console.error(e); done(1); return r.writeHead(500, head).end() }
    } else return r.writeHead(404, head).end()
    return r.writeHead(204, head).end()
  }
  const file = resolve(join(dir, path))
  if (!file.startsWith(dir + sep)) return r.writeHead(403, head).end()
  try { const data = await readFile(file); r.writeHead(200, { ...head, 'Content-Type': types[extname(file)] ?? 'application/octet-stream' }).end(data) } catch { r.writeHead(404, head).end() }
}).listen(0, '127.0.0.1', async () => {
  const profile = await mkdtemp(join(tmpdir(), 'bgpu-web-'))
  const binary = { win32: 'C:/Program Files/Google/Chrome/Application/chrome.exe', darwin: '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome' }
  // On Windows killing the parent can leave its children holding the profile open.
  // Ask just this browser to exit through an inherited pipe. No debugging port is opened.
  const pipe = process.platform === 'win32'
  const chrome = spawn(process.env.CHROME ?? binary[process.platform] ?? 'google-chrome', ['--headless=new', '--no-first-run', '--disable-sync', '--no-default-browser-check',
    ...(pipe ? ['--remote-debugging-pipe'] : []), `--user-data-dir=${profile}`, '--window-size=900,700', ...(process.env.CHROME_FLAGS?.split(' ') ?? []),
    `http://127.0.0.1:${server.address().port}/${page}`], { stdio: pipe ? ['ignore', 'ignore', 'ignore', 'pipe', 'pipe'] : 'ignore' })
  if (pipe) {
    chrome.stdio[3].on('error', () => {})
    chrome.stdio[4].on('error', () => {}).resume()
  }
  chrome.once('error', e => { console.error(e.message); done(1) })
  chrome.once('exit', () => done(1))
  const timer = setTimeout(() => { console.log(`timed out after ${limit} s`); done(1) }, limit * 1000)
  const code = await end
  clearTimeout(timer); server.close(); server.closeAllConnections()
  if (pipe && chrome.pid && chrome.exitCode === null) {
    chrome.stdio[3].write('{"id":1,"method":"Browser.close"}\0')
    const kill = setTimeout(() => chrome.kill(), 20000)
    await new Promise(r => { chrome.exitCode !== null ? r() : chrome.once('exit', r); setTimeout(r, 23000) })
    clearTimeout(kill)
  } else if (chrome.pid && chrome.exitCode === null) {
    chrome.kill()
    await new Promise(r => { chrome.exitCode !== null ? r() : chrome.once('exit', r); setTimeout(r, 3000) })
  }
  // On Windows a Chrome child can still have a file open. Retry the profile as a whole,
  // since retries at each level of a deep cache directory can take minutes.
  for (let attempt = 0; ; attempt++) {
    try { await rm(profile, { recursive: true, force: true }); break }
    catch (e) {
      if (attempt === 5) { console.warn('Could not remove temporary profile:', e.message); break }
      await new Promise(r => setTimeout(r, 200 * (attempt + 1)))
    }
  }
  process.exit(code)
})
