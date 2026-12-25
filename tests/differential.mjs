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
