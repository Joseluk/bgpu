// Bundle the examples as one local HTML file. No server, npm dependencies or network requests.
import { readFile, writeFile, mkdir, copyFile } from 'node:fs/promises'
import { join } from 'node:path'

const [wasm, dir] = process.argv.slice(2)
if (!dir) throw Error('usage: node tools/web-package.mjs EXAMPLES.wasm OUTPUT_DIRECTORY')
const code = await readFile(wasm)
const module = await WebAssembly.compile(code)
if (!WebAssembly.Module.exports(module).some(e => e.name === 'bgpu_examples_run')) throw Error('Expected the examples module')
const source = await readFile('pkg/bgpu-examples/kit/drawing.blood', 'utf8')
const names = [...source.matchAll(/Picture \{ name: "([^"]+)"/g)].map(m => m[1])
const data = async path => (await readFile(path)).toString('base64')
const parts = {
  module: code.toString('base64'),
  host: await data('pkg/bgpu-hal/web/bgpu.js'),
  windows: await data('pkg/bgpu-window/web.js'),
  logo: await data('assets/logo.svg'),
  names: JSON.stringify(names)
}
const html = (await readFile('tools/web-demo.html', 'utf8')).replace(/@@(\w+)@@/g, (_, key) => {
  if (!parts[key]) throw Error('Missing ' + key)
  return parts[key]
})
for (const [, name] of html.matchAll(/value="([\w-]+)"/g)) {
  if (!names.includes(name)) throw Error('Unknown example ' + name)
}
await mkdir(dir, { recursive: true })
await writeFile(join(dir, 'index.html'), html)
for (const path of ['LICENSE', 'THIRD-PARTY-NOTICES.md']) await copyFile(path, join(dir, path))
