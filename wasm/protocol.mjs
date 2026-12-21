// One isolated scanner and record store per WebAssembly instance.
export class ProtocolError extends Error {
  constructor(code) {
    super(`OSC 7501 rejected the input (${code})`)
    this.name = 'ProtocolError'
    this.code = code
  }
}

const encoder = new TextEncoder()
const decoder = new TextDecoder('utf-8', { fatal: true })

function bytes(input) {
  if (input instanceof Uint8Array) return input
  if (typeof input === 'string') return encoder.encode(input)
  throw new TypeError('Expected a string or Uint8Array')
}

function checkValue(key, value) {
  if (typeof value === 'number' && !Number.isFinite(value)) throw new ProtocolError('Input')
  if (['undefined', 'symbol', 'function'].includes(typeof value)) throw new ProtocolError('Input')
  return value
}

export async function createProtocol(source, {
  direction = 'terminal', capacity = 256, dropIdle = false,
} = {}) {
  if (!['terminal', 'program'].includes(direction)) throw new ProtocolError('Input')
  if (!Number.isSafeInteger(capacity) || capacity < 0) throw new ProtocolError('Input')
  const module = source instanceof WebAssembly.Module ? source : await WebAssembly.compile(source)
  const { exports: api } = await WebAssembly.instantiate(module)

  function call(operation, input, arg = 0) {
    if (input.length > 65536) throw new ProtocolError('Limit')
    const ptr = api.reserve(input.length)
    if (!ptr) throw new ProtocolError('Limit')
    new Uint8Array(api.memory.buffer, ptr, input.length).set(input)
    const out = operation(arg)
    // A call may grow memory, invalidating the previous view.
    const result = new Uint8Array(api.memory.buffer, out, api.response_len())
    const reply = JSON.parse(decoder.decode(result))
    if (reply.error) throw new ProtocolError(reply.error)
    return reply.ok
  }

  function request(command) {
    return call(api.request, encoder.encode(JSON.stringify(command, checkValue)))
  }

  request({ init: [direction === 'program', Math.min(capacity, 256), dropIdle] })
  return {
    defaults: () => request('defaults'),
    featureProbe: (terminator = 'st') => Uint8Array.from(request({ probe: terminator })),
    encode(message, terminator = 'st') {
      return Uint8Array.from(request({ encode: [message, terminator] }))
    },
    decode: input => call(api.decode, bytes(input)),
    decodeBody(input, terminator = 'st') {
      if (!['st', 'bel'].includes(terminator)) throw new ProtocolError('Input')
      return call(api.decode_body, bytes(input), terminator === 'bel')
    },
    feed(input) {
      const data = bytes(input)
      const events = []
      for (let i = 0; i < data.length; i += 16384) {
        for (const event of call(api.feed, data.subarray(i, i + 16384))) {
          if (event.bytes) event.bytes = Uint8Array.from(event.bytes)
          events.push(event)
        }
      }
      return events
    },
    finish: () => Uint8Array.from(request('finish')),
    apply: message => request({ apply: message }),
    records: () => request('records'),
    get: (id = null) => request({ get: id }),
    effectiveApp: (id = null) => request({ effective_app: id }),
    event: name => request({ event: name }),
    setDropIdle: enabled => request({ drop_idle: enabled }),
  }
}
