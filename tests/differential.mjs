// Compare public observations, including the exact wire bytes and error variants.
import { strict as assert } from 'node:assert'
import { execFileSync } from 'node:child_process'
import { readFileSync } from 'node:fs'
import { createProtocol, ProtocolError } from '../wasm/protocol.mjs'

const module = await WebAssembly.compile(readFileSync('build/protocol.wasm'))
const native = 'bazel-bin/tests/driver/driver'
const rust = 'build/differential/driver'
const streams = []

function add(name, data) {
  streams.push({ name, data: Buffer.from(data) })
}

function fixtures(name) {
  return JSON.parse(readFileSync(`tests/fixtures/${name}.json`)).cases
}

for (const { name, body } of fixtures('parse')) {
  add(name, `\x1b]7501;${body}\x07\x1b]7501;${body}\x1b\\`)
}
for (const { name, stream } of fixtures('scan')) add(name, stream)
assert.equal(streams.length, 166)

const frame = (body, end = '\x07') => '\x1b]7501;' + body + end
add('empty', '')
add('binary passthrough and partial prefix', Buffer.from([0, 255, 128, 27, 93, 55]))
add('frame split at adapter window', 'x'.repeat(16380) + frame('state=done:msg=5LiW55WM'))
add('ST split at adapter window', 'x'.repeat(16375) + frame('?', '\x1b\\'))
for (const end of ['\x07', '\x1b\\']) {
  const budget = 4096 - 7 - end.length
  for (const delta of [-1, 0, 1]) {
    add(`ignored bytes budget ${budget} + ${delta}`, frame('?'.padStart(budget + delta, '\0'), end))
  }
}
// The original reply fits, but spelling out the default kinds no longer fits.
add('expanded reply exceeds budget', frame('?:states=' + 'idle,'.repeat(815) + 'idle'))
add('evict, inherit, replace and clear', [
  ...Array.from({ length: 66 }, (_, i) => frame(`state=done:id=a${i}`)),
  frame('state=done:id=a2:app=weekend'), frame('state=working:id=a2/child:progress=0'),
  frame('state=clear:id=a3'), frame('state=clear:id=a2:msg=A'),
].join(''))

// A fixed seed identifies each stream independently of enumeration order.
function mixed(seed) {
  let state = seed
  function next(n) {
    state = (Math.imul(1664525, state) + 1013904223) >>> 0
    return (state >>> 8) % n
  }
  const fragments = [
    frame('state=idle'), frame('state=clear:id=x'), frame('state=working:id=x:progress=17'),
    frame('state=blocked:kind=auth:title=YQ==', '\x1b\\'), frame('?:states=done,idle:kinds=auth'),
    frame('?'), frame('state=done:id=x//y'), frame('state=done:msg=AA=='),
    '\x1b]7501;', '\x1b]750', '\x1bP', '\x1b\\', '\x07', '\x18', '\x1a',
  ]
  const parts = Array.from({ length: 1 + next(16) }, () => {
    const i = next(fragments.length + 2)
    return i < fragments.length
      ? Buffer.from(fragments[i])
      : Buffer.from(Array.from({ length: next(40) }, () => next(256)))
  })
  const bytes = Buffer.concat(parts)
  const changes = next(5)
  for (let i = 0; bytes.length && i < changes; i++) bytes[next(bytes.length)] = next(256)
  return bytes
}

for (let seed = 0; seed < 512; seed++) add(`mixed seed ${seed}`, mixed(seed))

function record(r, app = null) {
  return ['report', r.state, r.id, r.kind, r.progress, r.app, r.title, r.msg, app].join('\t')
}

function message(msg) {
  if (msg === 'query') return msg
  if ('report' in msg) return record(msg.report)
  if ('clear' in msg) return 'clear\t' + (msg.clear ?? '')
  const list = items => items.map(x => x + ',').join('')
  return ['reply', list(msg.reply.states), list(msg.reply.kinds)].join('\t')
}

async function wasmTrace(data, direction) {
  const api = await createProtocol(module, { direction, capacity: 64 })
  const lines = []
  const pending = []
  function flush() {
    if (pending.length) lines.push('bytes\t' + Buffer.concat(pending).toString('hex'))
    pending.length = 0
  }
  for (const item of api.feed(data)) {
    if (item.bytes) {
      pending.push(item.bytes)
      continue
    }
    flush()
    if (item.error) {
      lines.push([item.terminator, 'error', item.error].join('\t'))
      continue
    }
    lines.push(item.terminator + '\t' + message(item.message))
    try {
      const wire = api.encode(item.message, item.terminator)
      lines.push('wire\t' + Buffer.from(wire).toString('hex'))
    } catch (error) {
      if (!(error instanceof ProtocolError)) throw error
      lines.push('wire\t' + error.code)
    }
    api.apply(item.message)
  }
  const tail = api.finish()
  if (tail.length) pending.push(tail)
  flush()
  lines.push('records')
  for (const row of api.records()) lines.push(record(row, api.effectiveApp(row.id)))
  return lines.join('\n') + '\n'
}

const input = Buffer.concat(streams.flatMap(({ data }) => {
  const size = Buffer.alloc(4)
  size.writeUInt32LE(data.length)
  return [size, data]
}))

function traces(driver, direction, width) {
  const output = execFileSync(driver, ['differential', direction, String(width)], {
    input, encoding: 'utf8', maxBuffer: 32 * 1024 * 1024,
  })
  const parts = output.split('\0')
  assert.equal(parts.pop(), '')
  assert.equal(parts.length, streams.length, driver)
  return parts
}

for (const direction of ['terminal', 'program']) {
  const expected = traces(native, direction, 1)
  const actual = traces(rust, direction, 7)
  for (const [i, { name, data }] of streams.entries()) {
    const label = `${direction} case ${i} (${name})`
    assert.equal(actual[i], expected[i], 'Rust vs native: ' + label)
    assert.equal(await wasmTrace(data, direction), expected[i], 'Wasm vs native: ' + label)
  }
}
console.log(`Native, Rust and Wasm agree on ${streams.length} streams in both directions`)
