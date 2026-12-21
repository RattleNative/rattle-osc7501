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
