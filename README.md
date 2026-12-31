# rattle-osc7501

[![Native Rattle](https://github.com/RattleNative/rattle-osc7501/actions/workflows/native.yml/badge.svg)](https://github.com/RattleNative/rattle-osc7501/actions/workflows/native.yml)
[![WebAssembly](https://github.com/RattleNative/rattle-osc7501/actions/workflows/wasm.yml/badge.svg)](https://github.com/RattleNative/rattle-osc7501/actions/workflows/wasm.yml)
[![Shared source coverage](https://github.com/RattleNative/rattle-osc7501/actions/workflows/coverage.yml/badge.svg)](https://github.com/RattleNative/rattle-osc7501/actions/workflows/coverage.yml)

A Rattle library for the [Program Status Protocol, revision 0.4](https://www.superlogical.com/rex/docs/build/program-status). A CLI can report progress, a terminal can keep records for each pane, and a log viewer can extract reports from mixed output. The library leaves terminal I/O and presentation to the caller.

**[v1.0.0-rc.1](https://github.com/RattleNative/rattle-osc7501/releases/tag/v1.0.0-rc.1) is the first release candidate.** Pin the tag to reproduce the release. The API may change before 1.0. See the [JavaScript and Wasm guide](wasm/README.md) and [verification report](docs/VERIFICATION.md).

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
bazel_dep(name = "rattle_osc7501", version = "1.0.0-rc.1")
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

### Use the public registry for v0.11.0

The [community registry](https://github.com/papaonlegs/rattle-registry/tree/main/modules/rattle_osc7501) lists v0.11.0. For that release, keep the Rattle toolchain override, remove the `rattle_osc7501` override and set `bazel_dep(name = "rattle_osc7501", version = "0.11.0")`. Run the example with both registries enabled.

```sh
../rattle/rattle/build/bazel run \
  --registry=https://raw.githubusercontent.com/papaonlegs/rattle-registry/main \
  --registry=https://bcr.bazel.build //:status
```

Use the local override above with the [RC source archive](https://github.com/RattleNative/rattle-osc7501/releases/download/v1.0.0-rc.1/rattle_osc7501-1.0.0-rc.1.tar.gz) unpacked at the path in your override. For the v0.12.0 checkout, change the module version to `0.12.0`.

The Native Rattle workflow also [tests the source archive](docs/RELEASING.md#test-the-archive-from-a-separate-bazel-project) from an independent Bazel module on pull requests and pushes to main. It resolves `rattle_osc7501` through a temporary registry and runs the status example.

## Choose an entry point

| Input | API | Result |
|---|---|---|
| Feature detection | `feature_probe(end)` | A query followed immediately by primary device attributes (DA1) |
| Typed message | `encode(&message, end)` | One complete byte sequence, terminated by ST or BEL |
| One framed sequence | `decode(frame, direction)` | A message and its terminator |
| One framed sequence with the input kept alive (current checkout) | `decode_ref(frame, direction)` | A `MessageRef` and terminator. ID and app borrow the frame. Call `into_owned()` before releasing it. |
| Body from a VT parser | `decode_body(body, end, direction)` | A message, with the full frame size checked |
| Raw chunks | `Scanner::new(direction)`, `feed(chunk)`, `finish()` | Passthrough bytes, parsed sequences, or rejected sequences |
| Validated messages | `Store::apply(message)`, `get(id)`, `effective_app(id)` | Current records and inherited app names |

**Direction matters.** A bare `?` means a query in `Direction::ToTerminal` and a reply with default capabilities in `Direction::ToProgram`. To answer a query, encode `Message::Reply(Capabilities::default())` using the received terminator. Construct replies from local capabilities only. When probing, the host must handle the DA1 reply, a deadline, and unrelated keyboard input. A DA1 reply marks the end of the detection window.

**Sending and parsing have different rules.** The writer rejects invalid field combinations. The reader ignores unknown keys and drops inapplicable kinds and progress values. It checks limits and IDs on every occurrence before decoding the final values of repeated text fields. Text must be single-line UTF-8 encoded with standard Base64. The reader accepts padded and unpadded forms with zero trailing bits.

**Use one store per terminal.** An omitted ID is the root. An explicit empty ID is invalid. Each report replaces its entire record. `Message::Clear(None)` removes everything. Clearing `a` removes `a/b` and preserves `ab`. The store resolves app inheritance at lookup time and evicts the least recently updated record when adding a new one at capacity. Capacity defaults to 256 and is clamped to 64–256.

Send `Event::Prompt` or `Event::ProcessExit` to drop working and blocked records. Set `store.drop_idle = true` to drop idle records as well. Done and error records survive both events. A full reset clears the store. A soft reset leaves it unchanged.

**Streaming.** Feed successive chunks to the same scanner. Combine adjacent `Output::Bytes` as needed. At EOF, append the bytes from `finish()` to recover a partial prefix. An unfinished report is discarded. The scanner recognizes seven-bit OSC framing and treats DCS, SOS, PM, and APC payloads as opaque. It does not implement a complete VT emulator. Use `decode_body` if the host already parses VT sequences.

## Verification and tests

CI checks [public function contracts](docs/VERIFICATION.md#public-contract-check) and compares [native build outputs](docs/VERIFICATION.md#cross-runner-reproducibility) across two Linux images. The native library sets `#![total]`. Rattle checks termination and panic freedom under its execution assumptions. Only test functions opt out. See the [verification report](docs/VERIFICATION.md) for the evidence from contracts through the native executable and the [v0.12.0 report](https://github.com/RattleNative/rattle-osc7501/blob/v0.12.0/docs/VERIFICATION.md) for the previous pre-release.

| Evidence | What it covers |
|---|---|
| Implementation contracts | Report defaults, feature probe bytes, paths, apps, progress, state and kind tokens, Base64 loops, UTF-8, encoding and decoding all message variants, framing, scanner events, exact record lookup, inherited apps and store updates |
| Model theorems | Bounded, padded Base64 round trips, public codec round trips with BEL and ST, capacity, unique keys and eviction order across mixed store operations, and chunk-independent decoded events and store results through EOF |
| Runtime tests | Whole wire frames, UTF-8, malformed inputs, scanner event assembly, EOF, Wasm integration and three-way comparisons of native, Rust and Wasm traces |

The [round-trip proofs](osc7501/proofs/Roundtrip.antt) cover printable reports, valid clears and queries sent to a terminal, and capability replies that fit the wire budget sent to a program. The [pipeline proof](osc7501/proofs/Events.antt) shows that processing the same bytes in different chunks preserves the final store when the caller applies successful messages in order and continues after errors. The Wasm compatibility build removes Rattle annotations.

The [native workflow](.github/workflows/native.yml) checks Rattle contracts and AnTT theorems, runs public API tests, verifies that deliberate errors are rejected, and smoke-tests the optimized [benchmark](bench/src/main.rs). Use Bash, Python 3.9+, and the bootstrapped compiler. Set `BAZEL` to override the executable. Bazel 9.3.1 is the release reference. See the [toolchain matrix](docs/VERIFICATION.md#supported-native-toolchains) for the 9.3.0 compatibility checks.

```sh
../rattle/rattle/build/bazel build //osc7501
./check.sh
python3 tests/native_evidence.py
python3 tests/proofs.py
bench/run.sh 100000
bench/borrowed/run.sh 100000
```

The test suite includes all 185 [termstate vectors](tests/fixtures/README.md), generated text and store cases, and 10,000 deterministic stream mutations in both directions. LLVM measures the Rust compatibility build, which uses scalar equivalents of the native SIMD routines. Native Rattle verification runs separately on x86-64 Linux. The [ARM64 job](.github/workflows/coverage.yml) exercises the SIMD source using nightly Rust and uploads benchmark samples.

## Compatibility before 1.0

Testing the RC with an existing consumer? Please [report any regressions](https://github.com/RattleNative/rattle-osc7501/issues/new) with your platform, toolchain versions, previous working release and a minimal example. For terminal data, use a synthetic input that reproduces the behavior.

The [Bazel consumer](tests/consumer.py) checks that a separate module can build and run the status example from a source archive. It uses a temporary registry. [Registry PR #151](https://github.com/papaonlegs/rattle-registry/pull/151) records the independent v0.11.0 rebuild.

For upgrades, test the public Rattle API and the [JavaScript API](wasm/README.md) against your application. Keep the JavaScript adapter and Wasm binary from the same revision. CI [rebuilds v0.11.0 and v0.12.0 consumers](docs/VERIFICATION.md#previous-release-consumers) against the current public APIs. See the [1.0 compatibility policy](docs/STABILITY.md) for versioning rules and remaining release checks.

## Full WebAssembly API

Use [createProtocol](wasm/README.md) for encoding, decoding, feature detection, stream scanning, and record storage. The full module uses the Rust compatibility build. Install stable Rust and Node.js 24 or later, then run the following commands.

```sh
rustup target add wasm32-unknown-unknown
wasm/check.sh
```

```js
import { readFileSync } from 'node:fs'
import { createProtocol } from './wasm/protocol.mjs'

const pane = await createProtocol(readFileSync('build/protocol.wasm'))
pane.apply(pane.decodeBody('state=working:id=build:progress=40'))
console.log(pane.get('build').progress) // 40
```

## Optional WebAssembly field helpers

Build the [rattle-wasm SDK](https://github.com/RattleNative/rattle-wasm#quick-start) in a sibling checkout, then run `./check.sh --wasm` with Node.js. Set `RATTLE_WASM` to override the SDK executable. This produces `build/osc7501.wasm` for the three field operations.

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
