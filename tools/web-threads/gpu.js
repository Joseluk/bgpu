// The last worker has finished. The page now owns an immutable snapshot of all positions.
import { Host } from './bgpu.js'

export async function checkGpu(places) {
  if (!WebAssembly.Suspending) throw Error('The WebGPU test needs WebAssembly JSPI')
  const host = new Host(), trials = 6, copies = [], totals = []
  const data = new Uint8Array(places.buffer, places.byteOffset, places.byteLength)
  let expected = 0
  for (let i = 0; i < places.length; i += 4) {
    if (Math.abs(places[i]) <= 50 && Math.abs(places[i + 1]) <= 50 && Math.abs(places[i + 2]) <= 50) expected++
  }
  if (!expected || expected === places.length / 4) throw Error('Expected entities both inside and outside the box')

  let start, error
  const env = {
    ...host.imports(),
    bgpu_workers_copy: (p, n) => {
      if (n !== data.length) throw Error(`Expected ${data.length} bytes of positions, got ${n}`)
      start = performance.now()
      host.bytes(p, n).set(data)
      copies.push(performance.now() - start)
    },
    bgpu_workers_result: count => {
      totals.push(performance.now() - start)
      if (count !== expected) error = `Box count differs on trial ${totals.length}: GPU ${count}, CPU ${expected}`
    },
    bgpu_workers_error: (p, n) => { error = host.text(p, n) }
  }
  const { instance } = await WebAssembly.instantiateStreaming(fetch('gpu.wasm'), { env })
  host.program = instance.exports
  host.program.__wasm_call_ctors?.()
  const status = await WebAssembly.promising(host.program.bgpu_workers_run)(places.length / 4, trials)
  if (error || status || totals.length !== trials || copies.length !== trials) throw Error(error || 'Incomplete GPU run')
  // Leave out the first submission while the driver warms up. The copy is also included in the total.
  const median = times => times.slice(1).sort((a, b) => a - b)[2].toFixed(2)
  return `bgpu WebGPU: ${expected} entities in the box, CPU and GPU agree on all ${trials} trials. Median of five: ` +
    `${median(totals)} ms for copy + upload + compute + readback, including ${median(copies)} ms to copy ${data.length} bytes between modules`
}
