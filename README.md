# rattle-osc7501

[![Shared source coverage](https://github.com/RattleNative/rattle-osc7501/actions/workflows/coverage.yml/badge.svg)](https://github.com/RattleNative/rattle-osc7501/actions/workflows/coverage.yml)

A Rattle library for the [Program Status Protocol, revision 0.4](https://www.superlogical.com/rex/docs/build/program-status). A CLI can report progress, a terminal can keep records for each pane, and a log viewer can extract reports from mixed output. The library leaves terminal I/O and presentation to the caller.

## Send and receive a report

The [runnable example](examples/status/src/main.rs) uses Rattle's Rust dialect. It sends a report through the codec in memory and handles the next shell prompt.

```rust
use osc7501::{Direction, Event, Message, Report, State, Store, Terminator, decode, encode};

let mut report = Report::new(State::Working);
report.id = Some("build/test".to_string());
report.progress = Some(40);
report.msg = Some("Running tests".to_string());
let frame = encode(&Message::Report(report), Terminator::St).unwrap();

let (message, _) = decode(&frame, Direction::ToTerminal).unwrap();
let mut store = Store::default();
store.apply(message).unwrap();
assert_eq!(store.get(Some("build/test")).unwrap().progress, Some(40));

store.event(Event::Prompt);
assert!(store.records().is_empty());
```

The example unwraps known inputs. When processing external data, discard a rejected report without changing the store.

## Use the library in another Bazel module

Check out this repository and [Rattle](https://github.com/relationalproof/rattle/tree/5584ef617bb750a2ec46247d2822e75f1314264c) alongside your project. On x86-64 Linux, [bootstrap the Rattle compiler](https://github.com/relationalproof/rattle/blob/5584ef617bb750a2ec46247d2822e75f1314264c/rattle/README.md#building-from-source) once. Add these entries to your project's `MODULE.bazel` and adjust the paths if needed.

```starlark
bazel_dep(name = "rattle")
bazel_dep(name = "rattle_osc7501")
local_path_override(module_name = "rattle", path = "../rattle/rattle")
local_path_override(module_name = "rattle_osc7501", path = "../rattle-osc7501")
```

Use the public target in your `BUILD.bazel`.

```starlark
load("@rattle//bazel:rules.bzl", "rattle_binary")

rattle_binary(
    name = "status",
    deps = ["@rattle_osc7501//osc7501", "@rattle//library/std"],
)
```

Put your program in `src/main.rs` or `src/main.rt`. Run `../rattle/rattle/build/bazel run //:status` from your project root.

## Choose an entry point

| Input | API | Result |
|---|---|---|
| Typed message | `encode(&message, end)` | One complete byte sequence, terminated by ST or BEL |
| One framed sequence | `decode(frame, direction)` | A message and its terminator |
| Body from a VT parser | `decode_body(body, end, direction)` | A message, with the full frame size checked |
| Raw chunks | `Scanner::new(direction)`, `feed(chunk)`, `finish()` | Passthrough bytes, parsed sequences, or rejected sequences |
| Validated messages | `Store::apply(message)`, `get(id)`, `effective_app(id)` | Current records and inherited app names |

**Direction matters.** A bare `?` means a query in `Direction::ToTerminal` and a reply with default capabilities in `Direction::ToProgram`. To answer a query, encode `Message::Reply(Capabilities::default())` using the received terminator. Construct replies from local capabilities only.

**Sending and parsing have different rules.** The writer rejects invalid field combinations. The reader ignores unknown keys and drops inapplicable kinds and progress values. It checks limits and IDs on every occurrence before decoding the final values of repeated text fields. Text must be single-line UTF-8 encoded with standard Base64. The reader accepts padded and unpadded forms with zero trailing bits.

**Use one store per terminal.** An omitted ID is the root. An explicit empty ID is invalid. Each report replaces its entire record. `Message::Clear(None)` removes everything. Clearing `a` removes `a/b` and preserves `ab`. The store resolves app inheritance at lookup time and evicts the least recently updated record when adding a new one at capacity. Capacity defaults to 256 and is clamped to 64–256.

Send `Event::Prompt` or `Event::ProcessExit` to drop working and blocked records. Set `store.drop_idle = true` to drop idle records as well. Done and error records survive both events. A full reset clears the store. A soft reset leaves it unchanged.

**Streaming.** Feed successive chunks to the same scanner. Combine adjacent `Output::Bytes` as needed. At EOF, append the bytes from `finish()` to recover a partial prefix. An unfinished report is discarded. The scanner recognizes seven-bit OSC framing and treats DCS, SOS, PM, and APC payloads as opaque. It does not implement a complete VT emulator. Use `decode_body` if the host already parses VT sequences.

## Verification and tests

The [Rattle entry point](osc7501/src/lib.rt) has totality and functional contracts for explicit ID validation, decimal progress parsing, and the subtree predicate used by clearing and app inheritance. See the [AnTT definitions](osc7501/specs/Lib.antt) and [loop invariants](osc7501/proofs/Invariants.antt).

Bazel also checks the Rattle Rust-dialect modules. Their full protocol behavior, including round trips, scanner chunking, and store updates, is tested. There is no end-to-end functional proof of the complete protocol. Rattle is a [research preview with known limitations](https://github.com/anthropics/rattle#security-considerations).

From this repository, use Bash, Python 3.9+, and the bootstrapped compiler. Set `BAZEL` to override the default Bazel executable. The tested version is 9.3.1.

```sh
../rattle/rattle/build/bazel build //osc7501
./check.sh
```

The native test driver imports the public library. It runs all 145 parser, 21 scanner, and 19 store cases from [termstate](tests/fixtures/README.md), plus generated cases for Base64 limits, control characters, malformed UTF-8, and 3,600 mixed store operations. Successful parser cases round-trip through both terminators.

GitHub Actions runs [tests/coverage.sh](tests/coverage.sh) with Rust 2024 and matching LLVM tools. The script removes the Rattle contract lines from a temporary copy, runs the unit and integration suites, and requires at least 95% line coverage across the shared library sources, including inline tests. This measurement excludes the driver and does not check AnTT proofs. Run `./check.sh` to check the native Rattle build.

## Optional WebAssembly field helpers

Build the [rattle-wasm SDK](https://github.com/relationalproof/rattle-wasm#quick-start) in a sibling checkout, then run `./check.sh --wasm` with Node.js. Set `RATTLE_WASM` to override the SDK executable. This produces `build/osc7501.wasm` for the three field operations.

```js
import { readFileSync } from 'node:fs'
import { createFields } from './wasm/fields.mjs'

const fields = await createFields(readFileSync('build/osc7501.wasm'))
fields.validId('build/test')             // true
fields.inSubtree('build/test', 'build')  // true
fields.progress('007')                   // 7
fields.progress('101')                   // null
```

The JavaScript adapter accepts strings or byte arrays. Use `null` for the root in subtree comparisons. The Wasm backend and JavaScript adapter are tested separately and fall outside the Rattle proof boundary.

## License

[Apache-2.0](LICENSE). The bundled [termstate fixtures](tests/fixtures/README.md) retain their [MIT license](tests/fixtures/LICENSE-MIT).
