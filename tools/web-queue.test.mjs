// Exercise the host side of JSPI without a browser. Each submission completes only when the test says so.
import { test } from 'node:test'
import assert from 'node:assert/strict'
import { Host } from '../pkg/bgpu-hal/web/bgpu.js'

function queue() {
  const host = new Host(), work = []
  host.program = { memory: new WebAssembly.Memory({ initial: 1 }) }
  const device = host.keep({ queue: {
    submit() {},
    onSubmittedWorkDone() { return new Promise(resolve => work.push(resolve)) }
  } })
  const env = host.imports(fn => fn)
  const fence = env.bgpu_web_fence()
  return {
    submit: n => env.bgpu_web_submit(device, 0, 0, fence, n),
    wait: (n, timeout = -1) => env.bgpu_web_wait(fence, n, timeout),
    complete: () => work.shift()(),
    value: () => env.bgpu_web_fence_value(fence)
  }
}

test('waiting for an earlier submission does not wait for later work', { timeout: 2000 }, async () => {
  const q = queue()
  q.submit(1)
  q.submit(2)
  const first = q.wait(1)
  q.complete()
  assert.equal(await first, 1)
  assert.equal(q.value(), 1)
  assert.equal(await q.wait(2, 0), 0)
  q.complete()
  assert.equal(await q.wait(2), 1)
})

test('a gap waits for the next accepted submission and a timeout can be retried', { timeout: 2000 }, async () => {
  const q = queue()
  q.submit(1)
  q.submit(3)
  q.submit(4)
  q.complete()
  assert.equal(await q.wait(2, 1), 0)
  const gap = q.wait(2)
  q.complete()
  assert.equal(await gap, 1)
  assert.equal(q.value(), 3)
  assert.equal(await q.wait(1, 0), 1)
  q.complete()
  assert.equal(await q.wait(4), 1)
})

test('a read starts immediately and obtains a fresh view if wasm memory grows while it waits', async t => {
  if (!globalThis.GPUMapMode) {
    globalThis.GPUMapMode = { READ: 1 }
    t.after(() => { delete globalThis.GPUMapMode })
  }
  const host = new Host(), env = host.imports(fn => fn)
  host.program = { memory: new WebAssembly.Memory({ initial: 1 }) }
  let calls = 0, finish
  const buffer = {
    mapState: 'unmapped',
    mapAsync(mode, offset, size) {
      assert.deepEqual([mode, offset, size], [GPUMapMode.READ, 8, 4])
      calls++
      this.mapState = 'pending'
      return new Promise(resolve => { finish = () => { this.mapState = 'mapped'; resolve() } })
    },
    getMappedRange() { return new Uint8Array([5, 6, 7, 8]).buffer },
    unmap() { this.mapState = 'unmapped' }
  }
  const id = host.keep(buffer)
  env.bgpu_web_prepare_read(id, 8, 4)
  assert.equal(buffer.mapState, 'pending')
  const read = env.bgpu_web_read_buffer(id, 8, 16, 4)
  host.program.memory.grow(1)
  finish()
  assert.equal(await read, 1)
  assert.equal(calls, 1)
  assert.equal(buffer.mapState, 'unmapped')
  assert.deepEqual([...host.bytes(16, 4)], [5, 6, 7, 8])
})
