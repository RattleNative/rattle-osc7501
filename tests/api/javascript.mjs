// Public behavior pinned to the paired v0.12.0 adapter and binary.
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import * as protocol from '../../wasm/protocol.mjs'
import * as fields from '../../wasm/fields.mjs'

assert.deepEqual(Object.keys(protocol).sort(), ['ProtocolError', 'createProtocol'])
assert.deepEqual(Object.keys(fields), ['createFields'])
const { createProtocol, ProtocolError } = protocol
const binary = readFileSync('build/protocol.wasm')
const api = await createProtocol(binary)
const methods = [
  'apply', 'decode', 'decodeBody', 'defaults', 'effectiveApp', 'encode', 'event',
  'featureProbe', 'feed', 'finish', 'get', 'records', 'setDropIdle',
]
assert.deepEqual(Object.keys(api).sort(), methods)
for (const name of methods) assert.equal(typeof api[name], 'function', name)

const caps = {
  states: ['idle', 'working', 'done', 'blocked', 'error'],
  kinds: ['permission', 'question', 'auth'],
}
assert.deepEqual(api.defaults(), caps)
const root = {
  state: 'idle', id: null, kind: null, progress: null, app: null, title: null, msg: null,
}
const job = {
  state: 'blocked', id: 'a/b', kind: 'question', progress: 0,
  app: 'task', title: 'Ready?', msg: '✓',
}
const report = { report: job }
assert.deepEqual(api.decodeBody('state=idle'), { report: root })
assert.deepEqual(api.decodeBody('state=clear'), { clear: null })
assert.deepEqual(api.decodeBody('state=clear:id=a'), { clear: 'a' })
assert.equal(api.decodeBody('?'), 'query')
const program = await createProtocol(binary, { direction: 'program' })
assert.deepEqual(program.decodeBody('?'), { reply: caps })
const frame = api.encode(report)
assert.equal(frame.constructor, Uint8Array)
assert.equal(api.featureProbe().constructor, Uint8Array)
assert.deepEqual(api.decode(frame), { message: report, terminator: 'st' })
assert.deepEqual(api.feed(Uint8Array.of(255, ...frame)), [
  { bytes: Uint8Array.of(255) }, { message: report, terminator: 'st' },
])
assert.deepEqual(api.feed('\x1b]7501;state=bad\x07'), [{ error: 'State', terminator: 'bel' }])
assert.deepEqual(api.feed('\x1b]'), [])
assert.deepEqual(api.finish(), Uint8Array.of(27, 93))
assert.equal(api.get(), null)
assert.equal(api.apply({ report: { state: 'idle' } }), null)
assert.equal(api.apply(report), null)
assert.deepEqual(api.get(), root)
assert.deepEqual(api.records(), [root, job])
assert.equal(api.effectiveApp('a/b/c'), 'task')
assert.equal(api.setDropIdle(true), null)
assert.equal(api.event('prompt'), null)
assert.deepEqual(api.records(), [])

for (const [code, run] of [
  ['Input', () => api.apply({ report: { state: 'idle', extra: 1 } })],
  ['Framing', () => api.decode('?')],
  ['State', () => api.decodeBody('state=bad')],
  ['Id', () => api.encode({ clear: '' })],
  ['App', () => api.encode({ report: { state: 'idle', app: 'a/b' } })],
  ['Title', () => api.decodeBody('state=idle:title=AA==')],
  ['Message', () => api.decodeBody('state=idle:msg=AA==')],
  ['Progress', () => api.encode({ report: { state: 'working', progress: 101 } })],
  ['Kind', () => api.encode({ report: { state: 'idle', kind: 'auth' } })],
  ['Limit', () => api.decodeBody('x'.repeat(4097))],
]) {
  assert.throws(run, error => error instanceof ProtocolError &&
    error.name === 'ProtocolError' && error.code === code, code)
}
console.log('v0.12.0 JavaScript exports, 13 methods, data shapes and 10 errors passed')
