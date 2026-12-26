// The page lists and judges the tests in Blood. Each worker has a fresh copy of the same program.
import { Host } from './bgpu.js'

async function load(module, log, parent = {}) {
  const host = new Host()
  const onlyInPage = () => { throw Error('A worker tried to start another test') }
  const env = {
    ...host.imports(),
    bgpu_test_now: () => performance.now(),
    bgpu_test_log: (p, n) => log(host.text(p, n)),
    bgpu_test_wants: onlyInPage, bgpu_test_start: onlyInPage, bgpu_test_report: onlyInPage,
    bgpu_test_size: onlyInPage, bgpu_test_take: onlyInPage,
    ...parent
  }
  const instance = await WebAssembly.instantiate(module, { env })
  host.program = instance.exports
  host.program.__wasm_call_ctors?.()
  return host
}

async function test({ module, number }) {
  let said = '', status = 0
  const validation = message => { said += 'ERROR [WebGPU] ' + message.replaceAll('\n', '\n\t') + '\n' }
  console.error = (...parts) => validation(parts.join(' '))
  const host = await load(module, line => { said += line })
  const devices = []
  const keep = host.keep.bind(host)
  host.keep = x => {
    if (x instanceof GPUDevice) {
      devices.push(x)
      for (const kind of ['internal', 'out-of-memory', 'validation']) x.pushErrorScope(kind)
    }
    return keep(x)
  }
  try {
    status = await WebAssembly.promising(host.program.bgpu_gpu_tests_run)(number)
  } catch (e) {
    // A Blood assertion stops this instance. A missing import or a JS exception is a harness failure.
    status = e instanceof WebAssembly.RuntimeError && e.message === 'unreachable' ? 1 : 2
    said += e.stack + '\n'
  }
  // Wait for validation even for tests that do not read anything back.
  for (const d of devices) {
    for (let i = 0; i < 3; i++) {
      const error = await d.popErrorScope()
      if (error) validation(error.message)
    }
    await d.queue.onSubmittedWorkDone()
    d.destroy()
  }
  return { status, said }
}

function runWorker(module, number) {
  return new Promise(resolve => {
    const worker = new Worker(import.meta.url, { type: 'module' })
    const finish = result => { clearTimeout(timer); worker.terminate(); resolve(result) }
    const timer = setTimeout(() => finish({ status: 2, said: 'Timed out after 90 seconds' }), 90000)
    worker.onmessage = e => finish(e.data)
    worker.onerror = e => finish({ status: 2, said: e.message || 'Worker failed' })
    worker.postMessage({ module, number })
  })
}

async function post(path, body) {
  const response = await fetch(path, { method: 'POST', body })
  if (!response.ok) throw Error(`${path}: HTTP ${response.status}`)
}
async function suite() {
  if (!navigator.gpu) throw Error('WebGPU is unavailable')
  if (!WebAssembly.Suspending) throw Error('This browser needs WebAssembly JSPI')
  const module = await WebAssembly.compileStreaming(fetch('tests.wasm'))
  const filter = new URLSearchParams(location.search).get('filter') ?? ''
  const results = [], logs = []
  let name, output, start
  const host = await load(module, line => logs.push(post('/log', line.trimEnd())), {
    bgpu_test_wants: (p, n) => {
      name = host.text(p, n)
      start = performance.now()
      return name.includes(filter)
    },
    bgpu_test_start: new WebAssembly.Suspending(async number => {
      const { status, said } = await runWorker(module, number)
      output = new TextEncoder().encode(said)
      return status
    }),
    bgpu_test_size: () => output.length,
    bgpu_test_take: (p, n) => host.bytes(p, n).set(output),
    bgpu_test_report: (v, vn, p, n) => {
      const verdict = host.text(v, vn), why = host.text(p, n), ms = Math.round(performance.now() - start)
      const details = verdict === 'FailedAsExpected' ? new TextDecoder().decode(output) : why
      results.push({ name, verdict, why: details, ms })
      if (verdict === 'Failed' || verdict === 'FailedAsExpected') {
        const label = verdict === 'Failed' ? 'FAILED' : 'failed as expected'
        logs.push(post('/log', `${label} ${name} (${ms} ms) ${details.split('\n')[0]}`))
      }
    }
  })
  const code = await WebAssembly.promising(host.program.bgpu_gpu_tests_run)(0)
  await Promise.all(logs)
  await post('/save/results.json', JSON.stringify(results, null, 2))
  const count = v => results.filter(r => r.verdict === v).length
  if (results.some(r => !['Passed', 'FailedAsExpected', 'Skipped', 'Failed'].includes(r.verdict))) throw Error('Unknown verdict')
  await post('/log', `${results.length} selected, ${count('Passed')} passed, ${count('FailedAsExpected')} failed as expected, ${count('Skipped')} skipped, ${count('Failed')} failed`)
  return code || (count('Failed') || !count('Passed') && !count('FailedAsExpected') ? 1 : 0)
}

if (typeof document === 'undefined') {
  onmessage = e => test(e.data).then(r => postMessage(r), e => postMessage({ status: 2, said: e.stack }))
} else {
  try { await post('/done', String(await suite())) }
  catch (e) { await post('/log', e.stack); await post('/done', '1') }
}
