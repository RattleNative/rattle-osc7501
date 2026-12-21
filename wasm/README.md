# OSC 7501 for JavaScript

Build from the repository root with Bash, stable Rust with edition 2024 support, and Node.js 24 or later.

```sh
rustup target add wasm32-unknown-unknown
wasm/check.sh
```

Use `build/protocol.wasm` with [protocol.mjs](protocol.mjs) in Node.js or a browser. The module has no host imports. The full build uses rustc on the same sources as the compatibility coverage job. The smaller [fields module](fields.mjs) uses the direct Rattle backend and a different binary.

```js
import { readFileSync } from 'node:fs'
import { createProtocol } from './wasm/protocol.mjs'

const module = await WebAssembly.compile(readFileSync('build/protocol.wasm'))
const terminal = await createProtocol(module, { capacity: 128 })
const program = await createProtocol(module, { direction: 'program' })

const frame = program.encode({
  report: { state: 'working', id: 'build/test', progress: 40, msg: 'Running tests' },
})
terminal.apply(terminal.decode(frame).message)
console.log(terminal.get('build/test').progress) // 40
terminal.event('prompt')
console.log(terminal.get('build/test')) // null

const query = terminal.decode(program.encode('query', 'bel'))
if (query.message === 'query') {
  const reply = terminal.encode({ reply: terminal.defaults() }, query.terminator)
  console.log(program.decode(reply).message.reply.states)
}
```

For a browser, pass `await (await fetch('/protocol.wasm')).arrayBuffer()` to `createProtocol`. Compile the module once and instantiate it separately for each terminal or pane. Every instance owns its scanner and record store. The direction defaults to `terminal` and affects decoding and scanning. The default capacity is 256, clamped to 64 through 256. Set `dropIdle: true` to remove idle records at prompts and process exits.

## Data shapes

- A report looks like `{ report: { state: 'blocked', kind: 'question', id: 'deploy', title: 'Ready?' } }`. The other optional fields are `progress`, `msg`, and `app`. Omit unused fields on input. Decoded absent fields are `null`.
- Use `{ clear: 'deploy' }` for a subtree or `{ clear: null }` for all records.
- Use `'query'` for a query and `{ reply: { states: ['idle', 'done'], kinds: [] } }` for an explicit capability list. Use `defaults()` for the revision 0.4 lists.
- Terminators are `'st'` (default) and `'bel'`. Provide byte input as a `Uint8Array` or UTF-8 string. Split arbitrary streams as bytes to preserve Unicode and non-text data.

## Operations

| Method | Behavior |
|---|---|
| `encode(message, end)` | Return one framed `Uint8Array`. |
| `decode(bytes)` | Return `{ message, terminator }` for one frame. |
| `decodeBody(bytes, end)` | Return a message from a body without framing. |
| `featureProbe(end)` | Return the query and DA1 bytes for host-managed detection. |
| `feed(bytes)` | Return ordered events with `{ bytes }`, `{ message, terminator }`, or `{ error, terminator }`. |
| `finish()` | Return any partial prefix as bytes and reset the scanner. |
| `apply(message)` | Apply a valid report or clear. Feature messages leave records unchanged. |
| `get(id)`, `records()` | Read an independent snapshot of one record or all records in update order. A missing record returns `null`. |
| `effectiveApp(id)` | Resolve the closest app, including through missing parents. An omitted ID means the root. |
| `event(name)` | Handle `prompt`, `process_exit`, `reset`, or `soft_reset`. |
| `setDropIdle(enabled)` | Update the idle retention policy. |

Only the host calls `apply` or writes a reply. For mixed streams, forward passthrough bytes in order, handle each accepted message, and ignore rejected sequences. Append any bytes returned by `finish()` at EOF.

The adapter throws `ProtocolError` with a `code` for malformed protocol data or a rejected request. Scanner errors are events so later frames can still be consumed. Invalid byte input types throw `TypeError`. Each bridge request is limited to 65,536 bytes, including JSON overhead for structured operations. The scanner splits larger inputs into 16 KiB windows. The protocol frame limit remains 4,096 bytes.
