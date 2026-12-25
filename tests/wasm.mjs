import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { createProtocol, ProtocolError } from '../wasm/protocol.mjs'

const binary = readFileSync('build/protocol.wasm')
const module = await WebAssembly.compile(binary)
const terminal = await createProtocol(binary)
const program = await createProtocol(module, { direction: 'program' })
const defaults = {
  states: ['idle', 'working', 'done', 'blocked', 'error'],
  kinds: ['permission', 'question', 'auth'],
}
assert.deepEqual(terminal.defaults(), defaults)

function cases(name, count) {
  const { cases } = JSON.parse(readFileSync(`tests/fixtures/${name}.json`))
  assert.equal(cases.length, count)
  return cases
}

const defined = record => Object.fromEntries(Object.entries(record).filter(([, v]) => v !== null))

function project(msg) {
  if (msg === 'query') return { feature: defaults }
  if ('reply' in msg) return { feature: msg.reply }
  if ('clear' in msg) return { clear: msg.clear === null ? {} : { id: msg.clear } }
  return { report: defined(msg.report) }
}

function parse(api, body) {
  try {
    return api.decodeBody(body)
  } catch (error) {
    assert(error instanceof ProtocolError && error.code !== 'Input')
    return null
  }
}

for (const test of cases('parse', 145)) {
  const api = test.direction === 'reply' ? program : terminal
  const message = parse(api, test.body)
  assert.deepEqual(message ? project(message) : { discard: true }, test.expect, test.name)
  if (!message) continue
  if (message === 'query') assert.deepEqual(program.decodeBody(test.body), { reply: defaults })
  for (const terminator of ['bel', 'st']) {
    const wire = api.encode(message, terminator)
    assert(wire instanceof Uint8Array)
    assert.deepEqual(api.decode(wire), { message, terminator }, test.name)
  }
}

for (const test of cases('scan', 21)) {
  const raw = new TextEncoder().encode(test.stream)
  for (const width of new Set([1, 7, Math.max(1, raw.length)])) {
    const api = await createProtocol(module)
    const events = []
    let pending = []
    function flush() {
      if (pending.length) {
        events.push({ passthrough: Buffer.concat(pending).toString() })
        pending = []
      }
    }
    for (let i = 0; i < raw.length; i += width) {
      for (const item of api.feed(raw.subarray(i, i + width))) {
        if (item.bytes) {
          pending.push(item.bytes)
        } else {
          flush()
          const result = item.error ? { discard: true } : { sequence: project(item.message) }
          events.push({ ...result, terminator: item.terminator })
        }
      }
    }
    const tail = api.finish()
    if (tail.length) pending.push(tail)
    flush()
    assert.deepEqual(events, test.expect, test.name)
  }
}

for (const test of cases('store', 19)) {
  const api = await createProtocol(module, { capacity: test.capacity })
  for (const step of test.steps) {
    if ('report' in step) {
      const message = parse(api, step.report)
      if (message) api.apply(message)
    } else if (step.event) api.event(step.event)
    else api.setDropIdle(step.config.drop_idle)
  }
  const rows = api.records().map(record => {
    assert.deepEqual(api.get(record.id), record)
    return { id: record.id, ...defined({ ...record, effective_app: api.effectiveApp(record.id) }) }
  })
  const ids = new Set(rows.map(r => r.id))
  const expected = test.expect
  assert.equal(ids.size, rows.length)
  if (expected.records) {
    rows.sort((a, b) => Buffer.compare(Buffer.from(a.id ?? ''), Buffer.from(b.id ?? '')))
    assert.deepEqual(rows, expected.records, test.name)
  }
  if ('count' in expected) assert.equal(rows.length, expected.count, test.name)
  for (const id of expected.present ?? []) assert(ids.has(id), test.name)
  for (const id of expected.absent ?? []) assert(!ids.has(id), test.name)
}
console.log('Wasm passed 145 parser, 21 scanner, and 19 store vectors')

const invalid = { name: 'ProtocolError', code: 'Input' }
for (const options of [{ direction: 'invalid' }, { capacity: -1 }, { dropIdle: 1 }]) {
  await assert.rejects(createProtocol(module, options), invalid)
}
assert.throws(() => terminal.decode([]), TypeError)
assert.throws(() => terminal.decodeBody('?', 'bad'), invalid)
assert.throws(() => terminal.encode('query', 'bad'), invalid)
assert.throws(() => terminal.decodeBody(new Uint8Array(65537)), { code: 'Limit' })
assert.throws(() => terminal.event('invalid'), invalid)
assert.throws(() => terminal.apply({ report: { state: 'done', extra: 1 } }), invalid)
terminal.apply({ report: { state: 'idle', app: 'build' } })
terminal.event('soft_reset')
for (const value of [NaN, Infinity, undefined, Symbol('root')]) {
  assert.throws(() => terminal.apply({ clear: value }), invalid)
}
assert.throws(() => terminal.apply({ clear: '' }), { code: 'Id' })
assert.throws(() => terminal.apply({ report: { state: 'done', progress: 90 } }), { code: 'Progress' })
assert.equal(terminal.get().app, 'build')
assert.equal(terminal.effectiveApp(), 'build')
assert.equal(program.get(), null)
terminal.setDropIdle(true)
terminal.event('prompt')
assert.equal(terminal.get(), null)
assert.deepEqual(program.feed(terminal.encode('query')), [
  { message: { reply: defaults }, terminator: 'st' },
])
assert.deepEqual(terminal.feed(new Uint8Array()), [])
const prefix = new Uint8Array(81919).fill(255)
const frame = terminal.encode({ report: { state: 'done', msg: '✓'.repeat(682) } })
const events = terminal.feed(Buffer.concat([prefix, frame, Buffer.from('\x1b]75')]))
assert.deepEqual(terminal.finish(), new TextEncoder().encode('\x1b]75'))
assert.equal(events.pop().message.report.msg, '✓'.repeat(682))
assert.deepEqual(Buffer.concat(events.map(event => event.bytes)), Buffer.from(prefix))
assert.deepEqual(terminal.finish(), new Uint8Array())
console.log('Wasm passed input validation, isolation, and cross-window byte tests')
assert.equal(terminal.decodeBody('?bad:state=done').report.state, 'done')
assert.throws(() => program.decodeBody('?bad:state=done'), { code: 'Framing' })
assert.deepEqual(terminal.featureProbe(), new TextEncoder().encode('\x1b]7501;?\x1b\\\x1b[c'))
assert.deepEqual(terminal.featureProbe('bel'), new TextEncoder().encode('\x1b]7501;?\x07\x1b[c'))

// Exercise the exported ABI directly, including inputs the JS wrapper rejects.
const { exports: bridge } = await WebAssembly.instantiate(module)
function raw(operation, input, arg = 0) {
  const data = Buffer.from(input)
  const ptr = bridge.reserve(data.length)
  assert.notEqual(ptr, 0)
  new Uint8Array(bridge.memory.buffer, ptr, data.length).set(data)
  const result = operation(arg)
  return JSON.parse(Buffer.from(bridge.memory.buffer, result, bridge.response_len()).toString())
}
const request = value => raw(bridge.request, JSON.stringify(value))
assert.equal(bridge.response_len(), 0)
assert.deepEqual(request({ init: [false, 64, false] }), { ok: null })
assert.deepEqual(request({ apply: { report: { state: 'done', app: 'task' } } }), { ok: null })
assert.deepEqual(raw(bridge.feed, '\x1b]75'), { ok: [] })
for (const input of ['', '{', [0xff], 'null', '{"init":[false,64]}', '{"unknown":true}']) {
  assert.deepEqual(raw(bridge.request, input), { error: 'Input' })
}
assert.equal(raw(bridge.request, '"records"'.padEnd(65536)).ok[0].app, 'task')
assert.equal(bridge.reserve(65537), 0)
assert.equal(request({ get: null }).ok.app, 'task')
assert.deepEqual(raw(bridge.feed, '01;?\x07'), { ok: [{ message: 'query', terminator: 'bel' }] })
assert.deepEqual(raw(bridge.decode, '?'), { error: 'Framing' })
const exact = '?'.padEnd(4088)
assert.deepEqual(raw(bridge.decode_body, exact, 1), { ok: 'query' })
assert.deepEqual(raw(bridge.decode_body, exact, 0), { error: 'Limit' })
assert.deepEqual(raw(bridge.feed, [0xff, 0]), { ok: [{ bytes: [255, 0] }] })
assert.deepEqual(raw(bridge.feed, '\x1b]75'), { ok: [] })
assert.deepEqual(request({ init: [true, 256, true] }), { ok: null })
assert.deepEqual(request('finish'), { ok: [] })
assert.deepEqual(request('records'), { ok: [] })
assert.deepEqual(raw(bridge.decode, '\x1b]7501;?\x07'), {
  ok: { message: { reply: defaults }, terminator: 'bel' },
})
console.log('Wasm ABI passed request boundaries, error recovery and session reset')
