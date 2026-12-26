let program
onmessage = ({ data }) => {
  if (data.module) {
    program = new WebAssembly.Instance(data.module, { env: { memory: data.memory } }).exports
    program.__stack_pointer.value = data.stack
  } else {
    for (let i = 0; i < data.batch; i++) program.moves_step(data.places, data.length, data.speeds, data.length)
  }
  postMessage('done')
}
