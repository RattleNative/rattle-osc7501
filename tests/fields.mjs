import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'

import { createFields } from '../wasm/fields.mjs'

const helpers = await createFields(readFileSync('build/osc7501.wasm'))
assert.deepEqual(Object.keys(helpers).sort(), ['inSubtree', 'progress', 'validId'])
const { validId, inSubtree, progress } = helpers

// Compare against the path grammar using a separate implementation.
let checked = 0
function check(bytes) {
  const parts = bytes.toString('latin1').split('/')
  const expected = bytes.length <= 128 && parts.length <= 8 &&
    parts.every(s => s.length >= 1 && s.length <= 32 && !/[^A-Za-z0-9_.+-]/.test(s))
  assert.equal(validId(bytes), expected, bytes.toString('hex'))
  checked++
}
check(Buffer.alloc(0))
for (let a = 0; a < 256; a++) {
  check(Buffer.from([a]))
  for (let b = 0; b < 256; b++) check(Buffer.from([a, b]))
}
for (let depth = 1; depth <= 10; depth++) {
  for (let width = 0; width <= 34; width++) {
    check(Buffer.from(Array(depth).fill('X'.repeat(width)).join('/')))
  }
}
for (const len of [127, 128, 129]) check(Buffer.from(('A'.repeat(32) + '/').repeat(3) + 'b'.repeat(len - 99)))
console.log(`Wasm vs path grammar: ${checked} inputs passed`)

// Only project id fields from these fixtures. This does not test parsing.
if (process.argv[2]) {
  const { cases } = JSON.parse(readFileSync(process.argv[2]))
  let count = 0
  for (const { name, body, expect } of cases) {
    if (!expect.report && !expect.clear && !expect.discard) continue
    const ids = body.split(':').filter(p => p.startsWith('id=')).map(p => p.slice(3))
    if (ids.length === 0) continue
    assert.equal(ids.every(id => validId(Buffer.from(id))), !expect.discard, name)
    count++
  }
  assert.equal(count, 24, 'Check the fixture revision and projected cases')
  console.log(`termstate id projections: ${count} passed`)
}

const paths = [null, 'a', 'a/b', 'a/b/c', 'aa', 'ab', 'build/test', 'build', 'build-test']
for (const id of paths) {
  for (const parent of paths) {
    const expected = parent === null || id === parent || (id !== null && id.startsWith(parent + '/'))
    assert.equal(inSubtree(id, parent), expected)
  }
}
assert.equal(inSubtree('', null), false)
assert.equal(inSubtree('a', ''), false)
for (let i = 0; i <= 1000; i++) {
  assert.equal(progress(String(i).padStart(6, '0')), i <= 100 ? i : null)
}
for (const raw of ['', 'NaN', '1.0', '-1', '+2', ' 0', '9'.repeat(4088), '0'.repeat(4089)]) {
  assert.equal(progress(raw), null)
}
assert.equal(progress('0'.repeat(4086) + '41'), 41)
assert.throws(() => validId(null), TypeError)
console.log('Wasm path relationships and progress checks passed')
