// Literal revision 0.4 wire bodies checked against the published v0.12.0 Wasm.
// Inputs may be permissive. Expected bytes never come from the current encoder.
import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { readFileSync } from 'node:fs'
import { createProtocol } from '../../wasm/protocol.mjs'

const module = await WebAssembly.compile(readFileSync('build/protocol.wasm'))
const report = (state, fields = {}) => ({
  report: { state, id: null, kind: null, progress: null, app: null, title: null, msg: null, ...fields },
})
const vectors = [
  [report('idle'), 'state=idle'],
  [report('done'), 'state=done', ' state = idle :unknown=x:state=done '],
  [report('working', { progress: 0 }), 'state=working:progress=0', 'progress=000:state=working'],
  [report('working', { id: 'b', progress: 100 }), 'state=working:id=b:progress=100'],
  [report('error', { msg: 'é' }), 'state=error:msg=w6k='],
  [report('blocked', { id: 'a/b', kind: 'auth', progress: 9, app: 'cli', title: 'A', msg: '✓' }),
    'state=blocked:id=a/b:kind=auth:progress=9:app=cli:title=QQ==:msg=4pyT',
    'msg=4pyT:title=QQ==:kind=auth:app=cli:id=a/b:progress=09:state=blocked'],
  [{ clear: null }, 'state=clear'],
  [{ clear: 'job/1' }, 'state=clear:id=job/1'],
  ['query', '?'],
  [{ reply: { states: [], kinds: [] } }, '?:states=:kinds='],
  [{ reply: { states: ['done', 'blocked', 'done'], kinds: ['auth', 'question'] } },
    '?:states=done,blocked,done:kinds=auth,question'],
  [{ reply: { states: ['idle', 'working', 'done', 'blocked', 'error'],
    kinds: ['permission', 'question', 'auth'] } },
    '?:states=idle,working,done,blocked,error:kinds=permission,question,auth', '?'],
]
const drivers = process.argv.slice(2)
for (const direction of ['terminal', 'program']) {
  const api = await createProtocol(module, { direction })
  const batch = []
  const expected = []
  for (const [message, canonical, input = canonical] of vectors) {
    if ((direction === 'program') !== (typeof message === 'object' && 'reply' in message)) continue
    for (const [end, suffix] of [['bel', '\x07'], ['st', '\x1b\\']]) {
      const frame = body => Buffer.from('\x1b]7501;' + body + suffix)
      const wire = frame(canonical)
      const source = frame(input)
      const label = direction + ' ' + end + ' ' + canonical
      assert.deepEqual(api.encode(message, end), Uint8Array.from(wire), label)
      assert.deepEqual(api.decode(source), { message, terminator: end }, label)
      assert.deepEqual(api.decode(wire), { message, terminator: end }, label)
      const size = Buffer.alloc(4)
      size.writeUInt32LE(source.length)
      batch.push(size, source)
      expected.push('wire\t' + wire.toString('hex'))
    }
  }
  for (const driver of drivers) {
    const traces = execFileSync(driver, ['differential', direction, '1'], {
      encoding: 'utf8', input: Buffer.concat(batch),
    }).split('\0')
    assert.equal(traces.pop(), '')
    assert.equal(traces.length, expected.length)
    for (const [i, trace] of traces.entries()) {
      assert.deepEqual(trace.split('\n').filter(s => s.startsWith('wire\t')),
        [expected[i]], driver + ' ' + direction + ' frame ' + i)
    }
  }
}
console.log('Golden frames passed:', vectors.length * 2, 'frames on Wasm and', drivers.length, 'drivers')
