// Direct frame decoding is separate from scanner recovery and cancellation.
import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { readFileSync } from 'node:fs'
import { createProtocol, ProtocolError } from '../../wasm/protocol.mjs'

const module = await WebAssembly.compile(readFileSync('build/protocol.wasm'))
const drivers = process.argv.slice(2)
let checked = 0
for (const direction of ['terminal', 'program']) {
  const api = await createProtocol(module, { direction })
  function check(input, code, label) {
    const context = direction + ' ' + label
    assert.throws(() => api.decode(input),
      error => error instanceof ProtocolError && error.code === code, context)
    for (const driver of drivers) {
      const value = execFileSync(driver, ['decode-error', direction], { input, encoding: 'utf8' })
      assert.equal(value, code + '\n', driver + ' ' + context)
    }
    checked++
  }
  check(Buffer.alloc(4097), 'Framing', 'missing prefix before size')
  check(Buffer.from('\x1b]7501;' + 'x'.repeat(4090)), 'Framing', 'missing ending before size')
  for (const [end, suffix] of [['bel', '\x07'], ['st', '\x1b\\']]) {
    const frame = body => Buffer.concat([Buffer.from('\x1b]7501;'), Buffer.from(body), Buffer.from(suffix)])
    const limit = 4096 - frame('').length
    const cases = [
      ['\x18'.padEnd(limit + 1, 'x'), 'Limit', 'size before cancellation'],
      ['\x18'.padEnd(limit, 'x'), 'Framing', 'cancellation at exact limit'],
      ['state=bad:id=/:title=AA==\x1b', 'Framing', 'escape before fields'],
      ['?:abcdefghijklmnopq=x', direction === 'program' ? 'Limit' : 'Framing', 'direction before key length'],
    ]
    if (direction === 'terminal') {
      cases.push(
        ['state=bad:title=AA==:id=/:msg=AA==', 'Id', 'collect before decoding text'],
        ['id=:id=a:state=done', 'Id', 'bad first ID cannot be overwritten'],
        ['id=/:abcdefghijklmnopq=x', 'Id', 'first invalid pair wins'],
        ['abcdefghijklmnopq=x:id=/', 'Limit', 'overlong unknown key before ID'],
        ['title=' + '!'.repeat(257) + ':title=QQ==:id=/', 'Limit', 'length before filtering'],
        ['state=bad:msg=AA==:title=AA==', 'Title', 'title before message and state'],
        ['state=clear:msg=AA==', 'Message', 'message before clear'],
        ['state=bad:msg=/w==', 'Message', 'invalid UTF-8 before state'],
        ['state=bad:title=QQ=', 'Title', 'padding before state'],
        ['state=bad:kind=unknown:progress=999', 'State', 'unknown state'],
        [Buffer.concat([Buffer.from('id='), Buffer.of(255)]), 'Id', 'raw invalid UTF-8 ID'],
      )
    } else {
      cases.push(['state=bad:id=/', 'Framing', 'report in reply direction'])
    }
    for (const [body, code, label] of cases) check(frame(body), code, end + ' ' + label)
  }
}
console.log('Malformed frames and exact error precedence passed:', checked, 'cases')

const api = await createProtocol(module)
api.apply({ report: { state: 'done' } })
const before = api.records()
const report = { state: 'idle', id: '/', app: 'a/b', kind: 'auth', progress: 101, title: '', msg: '' }
for (const [key, code] of Object.entries({
  id: 'Id', app: 'App', kind: 'Kind', progress: 'Progress', title: 'Title', msg: 'Message',
})) {
  const expected = error => error instanceof ProtocolError && error.code === code
  for (const end of ['bel', 'st']) assert.throws(() => api.encode({ report }, end), expected)
  assert.throws(() => api.apply({ report }), expected)
  assert.deepEqual(api.records(), before)
  delete report[key]
}
console.log('Typed validation order and atomic rejection passed: 6 cases')
