# Verification and testing

This describes the current checkout. The [v0.12.0 report](https://github.com/RattleNative/rattle-osc7501/blob/v0.12.0/docs/VERIFICATION.md) records the scope of the previous pre-release.

## What Rattle checks

Run `./check.sh` with the compiler and Bazel described in the [native workflow](../.github/workflows/native.yml). The build checks the library, its unit tests, a separate consumer, and the status example. Set `BAZEL_JOBS=1` on memory-constrained machines.

| Area | Checked property | Scope |
|---|---|---|
| [Paths, apps and progress](../osc7501/src/lib.rt) | Explicit ID grammar, single-segment app names of 1–32 allowed bytes, subtree membership, decimal parsing and printing, and percentage recovery for 0 through 100 | Total functions and [AnTT definitions](../osc7501/specs/Lib.antt) |
| [Base64 blocks](../osc7501/src/base64.rt) | Symbol conversion, sextet bounds, rejection of invalid symbols, three-byte round trips and zero unused bits in short groups | Total functions and [block inverses](../osc7501/specs/Base64.antt) |
| Base64 lists | Appending preserves the existing output. Decoding a padded encoding returns the input exactly when its byte length fits the limit. | Contracts on the encoder, padding removal, size calculation and decoder with [loop invariants](../osc7501/proofs/Invariants.antt) and the `bounded_roundtrip` theorem |
| [Wire tokens](../osc7501/src/tokens.rt) | State and kind spellings round-trip. Only blocked reports allow kinds. Working and blocked reports allow progress. Each terminator leaves the exact body budget. | Total functions and [token specifications](../osc7501/specs/Tokens.antt) |
| [Canonical frames](../osc7501/specs/Lib.antt) | `frame_roundtrip` recovers every admissible report and its BEL or ST terminator from the serialized bytes | [Writer and unframer contracts](../osc7501/src/wire.rt), [model of field splitting and collection](../osc7501/specs/Wire.antt) and `report_roundtrip` |
| [Report construction](../osc7501/src/model.rt) | `Report::new` preserves the supplied state and sets ID, kind, progress, app, title and message to `None` | The `new_report` specification covers all five states |
| [Feature detection](../osc7501/src/encode.rt) | `feature_probe` emits the framed query with the requested BEL or ST terminator followed by the three DA1 bytes `1b 5b 63` | The postcondition covers the returned bytes. The caller handles terminal replies and timeouts. |
| [Public decoder](../osc7501/src/decode.rt) | Exact result or error for both directions, including reports, clears, queries and capability replies | [Field collection](../osc7501/src/parser.rt), [reply lists](../osc7501/src/caps.rt), [UTF-8](../osc7501/src/text.rt) and the `decode_body` and `decode` specifications |
| [Public report round trip](../osc7501/proofs/Roundtrip.antt) | `encode_decode` proves successful encoding and exact recovery of each printable report and its BEL or ST terminator | Public report encoder contract and public decoder contract with `ToTerminal` |
| [Clear and query](../osc7501/proofs/Roundtrip.antt) | `clear_roundtrip` preserves an absent or valid UTF-8 path. `query_roundtrip` preserves a query. | Both terminators with `ToTerminal`. In the opposite direction a bare query decodes as the default capability reply. |
| Capability replies | `reply_roundtrip` preserves empty lists, order and duplicates in both lists. `reply_overflow` gives `Error::Limit` above 4,096 bytes. | `ToProgram` with BEL or ST. The budget includes framing. |
| Canonical report length | With up to 72 bytes of fixed syntax and bounded fields, the modeled padded output fits in 3,220 bytes | `body_bound` proves a 3,211-byte body limit for canonical reports. The longest frame adds seven header bytes and two ST bytes. The public driver exercises both terminators at maximum field lengths. |
| [Record changes](../osc7501/src/store.rt) | Lookup by ID, exact replacement or oldest eviction on success, capacity bound, and unchanged rows on a returned error | Postconditions on the record operations using the [store model](../osc7501/specs/Store.antt) and [loop invariants](../osc7501/proofs/Invariants.antt) |
| Clearing and lifetime | Exact surviving rows in order and nonincreasing length, including optional idle removal | Record filters called by the store |
| App resolution | The longest matching ancestor path with an app wins, including the record itself and the root | Resolution over the current ordered rows |
| [Streams](../osc7501/specs/Stream.antt) | Splitting input preserves the final state, buffered body and normalized raw event trace through EOF. The counter saturates at 4,089. | `frame_chunks`, `event_chunks`, `coalesce` and `finish_chunks` use the [scanner transition and buffer specifications](../osc7501/src/framing.rt). |

## How the models connect to the code

- **Base64.** The [byte codec](../osc7501/src/base64.rt) implements `padded`, `strip`, `size`, `recover` and `decode`. Each loop decreases the length of the remaining slice. The [list theorems](../osc7501/specs/Base64.antt) connect those contracts for arbitrary finite byte lists, including both partial tails and insufficient output limits. [Text decoding](../osc7501/src/text.rt) uses the core library’s UTF-8 decision lemmas. The byte loop rejects C0, DEL and the UTF-8 encodings of C1 on valid text.
- **Native SIMD.** [Classification](../osc7501/specs/Lanes.antt) proves the vector operations agree with the alphabet for all bytes. [Packing](../osc7501/specs/Packing.antt) relates the shifts and additions to four or eight consecutive little-endian words. The [implementation proofs](../osc7501/proofs/Lib.antt) connect four words to twelve output bytes, verify that `compact32` emits all 24 bytes from eight words in wire order and check the scalar tail. The text proof shows that two eight-byte windows cover all bytes of a string of length 8–16, and that printable ASCII satisfies both the framing check (`ascii_intact`) and the single-line rule. The delimiter proof covers any byte. The parser finds both the colon and equals sign in the first sixteen bytes (eight for inputs of length 8–15) and bounds the key by the current pair, even when the first equals sign belongs to the next field. This covers the [native routines](../osc7501/src/lanes.rt) under the Rattle SIMD contracts. The standalone experiment below has different code.
- **Reports.** The [round-trip proof](../osc7501/proofs/Roundtrip.antt) starts with `Printable`. This requires the existing `admissible` path, app, state, progress and byte limits, UTF-8 for strings and single-line title and message values. `walk_pieces` relates the byte loop to colon splitting. `collect_report` recovers all seven slots, including padded Base64. `report` reconstructs the typed value. `encode_decode` combines the [writer](../osc7501/src/encode.rt) and [decoder](../osc7501/src/decode.rt) specifications and proves that both succeed. The inverse claim that arbitrary accepted input re-encodes byte for byte would be false because decoding accepts noncanonical forms.
- **Permissive input.** The [decoder specification](../osc7501/specs/Lib.antt) checks the body budget before framing controls and direction. Each field splits at its first equals sign. Length and ID checks precede value filtering. Unknown keys leave the report unchanged after field checks. The last syntactically accepted occurrence wins. The decoder checks title and message before acting on a clear or rejecting an unknown state. Capability lists retain known tokens in order, including duplicates. These contracts capture implementation policy. The pinned conformance vectors independently check examples against the protocol.
- **Scanner.** `framing::step` handles prefix overlap, cancellation, opaque strings and terminators. `buffer` specifies changes to retained and passthrough bytes. `finish` releases partial prefixes at EOF. Raw events describe individual passthrough bytes or complete bodies with wire lengths and terminators. The [public scanner](../osc7501/src/scan.rt) assembles runs and calls `decode_body`. The `feed` contract preserves the direction and gives the final state and normalized output. `decoded_trace` and `through_eof` in [Events.antt](../osc7501/proofs/Events.antt) relate those outputs to the raw model. Only the grouping of adjacent passthrough bytes can vary.
- **Store lookup and capacity.** The private window invariant ties one suffix tag to each live row. A missing tag rules out a match. A matching tag still requires exact lookup. The public `get` contract distinguishes the root (`None`) from an empty ID and requires an exact match. `effective_app` rejects invalid paths and resolves the closest app on the path or its ancestors. The [capacity theorem](../osc7501/proofs/StoreBounds.antt) starts from any requested capacity. Across every finite sequence of message attempts, lifetime events and changes to `drop_idle`, the capacity remains at its initial value clamped to 64–256 and the record count stays within it.
- **Uniqueness and eviction.** In [StoreOrder.antt](../osc7501/proofs/StoreOrder.antt), `store_unique` starts with an empty store and proves that no address occurs twice after any finite history. `store_order` equates indexed updates with replay by key. A successful report removes its previous record, if any, and appends the replacement. A new address at capacity drops only the oldest record. Other records keep their relative order. Replay shares validation, clear and lifetime rules with the model. [Runtime tests](../tests/conformance.py) also check refresh, eviction, process exit and clear at capacities 64, 97 and 256.
- **Store and pipeline.** [Store](../osc7501/src/store.rt) contracts cover initial capacity, record order, exact errors, atomic updates and lifetime events. The [pipeline theorem](../osc7501/proofs/Events.antt) covers any finite partition of the same input, including empty chunks. The modeled consumer applies each decoded success in order, ignores passthrough and continues on errors. It introduces no external lifetime events between chunks. Host scheduling, other error policies and terminal I/O remain outside the theorem.

## Public contract check

Before compiling, `./check.sh` runs [the source check](../tests/contracts.py) and its [regression tests](../tests/test_contracts.py). It looks for explicit `pub fn` declarations throughout `osc7501/src`, including inherent methods. Each needs a nonempty `ensures` clause. Explicit return types require a reference to `result`, and mutable receivers require `self.new`. The check also flags new Rust source files in this directory. Run `python3 tests/contracts.py` for a quick count and source locations on failure.

This is a structural check for the syntax used here. It cannot judge the strength of a clause or resolve generated code, trait methods or re-exports. Rattle checks the actual obligations. Trait implementations inherit their contracts, so the unit suite separately exercises the defaults for `Capabilities` and `Store`.

## Proof boundary

The [crate root](../osc7501/src/lib.rt) sets `#![total]`. This makes termination and panic freedom the defaults under the [pinned language reference](https://github.com/relationalproof/rattle/blob/5584ef617bb750a2ec46247d2822e75f1314264c/rattle/docs/REFERENCE.md). All production library modules use native Rattle. The [Wasm build script](../wasm/build.rs) adds Serde derives only to its generated Rust copy of the model. Only unit tests use the Rust dialect in this crate and opt out with `#[partial]` so that failed assertions can report errors. The trimming loops use the remaining slice length as a decreasing measure.

Totality does not guarantee successful allocation, sufficient stack or functional correctness. The store contracts describe returned results. Rattle is a [research preview](https://github.com/anthropics/rattle#security-considerations). The JavaScript adapter and host application fall outside the native proof.

After a successful build, run `python3 tests/proofs.py`. The suite makes 86 separate changes in temporary packages and requires a specific rejection for each. CI splits these checks across three jobs. [Suite tests](../tests/test_proofs.py) check that every case appears exactly once and every replacement site is unique. These include a panic and an infinite loop in the report constructor, changed report defaults, loss of state in a single-field report, corrupted feature query and DA1 bytes, incorrect field keys, a corrupted round-trip conclusion, wrong decoder errors, broken framing, a key extending past its pair, an incorrect equals delimiter, reordered Base64 output, a missed cancellation, a reversed idle policy, a dropped chunk, inverted key and path checks, a policy change that overwrites capacity, missed eviction, an incorrect uniqueness predicate and a skipped replay step. An unrelated compiler or build error fails the test.

## How far the native proof reaches

The [community ledger](https://madewithrattle.com/p/rattle-osc7501) separates four questions. Its review status is independent of our CI. Run `./check.sh` followed by `python3 tests/native_evidence.py` on x86-64 Linux. The Native Rattle job records the executable digest in its summary and uploads a [native evidence ZIP](RELEASING.md#check-native-evidence).

| Layer | Evidence and limit |
|---|---|
| Contract | Read each function's postconditions and the definitions above. Mutation tests check that specific wrong implementations fail. A contract for one function says nothing about unrelated APIs. |
| MIR | Rattle checks the library theorem and typing. Contracts refer to MIR. Correct translation from source to MIR remains an assumption. |
| x86 bytes | The [status example](../examples/status/BUILD.bazel) has a whole-program verdict that includes the library. CI compares the executable to the verdict output, checks the ELF architecture and runs it. A library archive has no standalone executable. |
| x86 model | The verdict uses checked Linux logic. The [backend theorem](https://github.com/relationalproof/rattle/blob/5584ef617bb750a2ec46247d2822e75f1314264c/rattle/compiler/backend/refinement/README.md) relates the native executable to MIR under the [threat model](https://github.com/relationalproof/rattle/blob/5584ef617bb750a2ec46247d2822e75f1314264c/rattle/docs/THREAT_MODEL.md). CI does not independently verify the compiler binary or the model against hardware. |

This evidence concerns one native build. It does not establish that every API has a functional contract, that every consumer has a verified build, or that the Wasm artifact shares the native backend guarantee.

## Runtime checks

- The native suite runs unit tests and the public API tests in [tests/driver](../tests/driver/src/public.rs). The driver splits UTF-8 reports at every byte boundary for both terminators and all three Base64 tail lengths. It checks 4,080 combinations of state, kind, progress and terminator and all 16 presence masks for ID, app, title and message. Invalid typed updates must leave the store unchanged.
- [Conformance](../tests/conformance.py) exercises all 145 parser, 21 scanner, and 19 store cases from the [pinned fixtures](../tests/fixtures/README.md). The suite also checks text boundaries, malformed UTF-8, control characters, and 3,600 store operations against a separate Python model.
- [Stream mutations](../tests/driver/src/fuzz.rs) compare whole-buffer, byte-at-a-time, and pseudorandom chunks in both directions. They normalize adjacent passthrough runs, check EOF, and exercise both terminators. An expanded reply can exceed the frame limit when defaults become explicit.
- [Wasm tests](../tests/wasm.mjs) run the same 185 vectors against the compiled module along with input validation, instance isolation, byte preservation across internal windows, and memory growth. Direct calls to the compiled exports check the 65,536-byte request limit, recovery after malformed requests and session reinitialization. The optional direct Rattle field build has [separate grammar checks](../tests/fields.mjs).

The default run uses 10,000 deterministic seeds. Run a longer campaign, isolate a seed, or replay raw bytes after building the driver.

```sh
FUZZ_CASES=100000 ./check.sh
bazel-bin/tests/driver/driver fuzz 1234 1 < /dev/null
bazel-bin/tests/driver/driver replay < sample.bin
```

## Cross-backend comparison

After `./check.sh`, install the `wasm32-unknown-unknown` Rust target and run `wasm/build.sh` followed by [tests/differential.sh](../tests/differential.sh) with Node.js 24. Rebuild both binaries from the same checkout before comparing them.

The [comparison](../tests/differential.mjs) runs 690 streams in both directions. It combines 166 fixture streams, 12 boundary cases and 512 generated streams. Native Rattle receives one byte at a time, rustc receives seven and the JavaScript adapter receives the whole stream. After merging adjacent passthrough bytes, the test compares decoded events, error variants, re-encoded bytes, EOF output, record order and inherited apps. All three builds share protocol source, so the pinned fixtures and separate Python model remain important for catching shared errors.

## Compatibility baselines

These checks use v0.12.0 (commit `96e339d530b2c97121173906d82438321ec2924b`) as the reference.

| Command | What fails the check |
|---|---|
| `tests/api/check.sh` | Differences from the [native declaration snapshot](../tests/api/v0.12.0.txt) plus the [borrowed API additions](../tests/api/borrowed.txt). The coverage job uses Cargo with the test tool’s lockfile. The candidate listing is written to `build/api.txt`. |
| `wasm/check.sh` | Changed [JavaScript exports, methods, results or errors](../tests/api/javascript.mjs) and incorrect golden frames on the compiled full Wasm module. |
| `./check.sh --wasm` | Native failures or a changed set of methods on the optional direct field helper. This requires the sibling Rattle Wasm SDK. |
| `tests/differential.sh` | After the native and full Wasm builds, compare all three implementations and check their output against the [fixed frames](../tests/api/wire.mjs). |

The [snapshot tool](../tests/api/src/main.rs) parses the same Rust-compatible source used by the coverage build. It records explicit public declarations, re-exports, derives, methods, constants and trait implementations, excluding function bodies and private named fields. This is a conservative source comparison. Module moves, parameter renames and additions can require review even when existing calls still compile. It cannot prove semantic equivalence, resolve every re-export or establish binary compatibility.

The wire suite specifies 12 messages with both BEL and ST, covering all four message variants. Expected bodies are literal bytes verified against the published v0.12.0 Wasm package. Some inputs contain reordered, duplicate or unknown fields or decimal padding. The native and rustc scanners must re-encode each input to the expected frame. Wasm also encodes the typed value directly and decodes both input and canonical frames. These fixed expectations can catch regressions shared by all three builds.

When changing the API, inspect the generated diff and record the compatibility impact under the [release policy](STABILITY.md). Keep the existing baseline for ordinary changes. For an intentional baseline transition, generate declarations from the reviewed release tag, retain the old consumer tests and document changed expectations separately from the implementation.

The [error suite](../tests/api/errors.mjs) passes 44 malformed frames directly to the decoders. It checks the first reported error across both directions and terminators, including a malformed envelope before the size check, cancellation at and above the body limit, invalid ID before text decoding, title before message, and text before state or clear. Scanner cancellation has separate semantics. Six typed report cases remove one violation at a time in ID, app, kind, progress, title and message order. Encoding with either terminator and applying to a populated store must produce the same error and preserve the previous records. The expected results were checked against the v0.12.0 Wasm release.

## Previous release consumers

In a Git checkout containing both [v0.11.0](https://github.com/RattleNative/rattle-osc7501/commit/2a4da93afdfa53e3a0a642d3909666676b8ef88f) and [v0.12.0](https://github.com/RattleNative/rattle-osc7501/commit/96e339d530b2c97121173906d82438321ec2924b), run `wasm/build.sh` and then [tests/previous.sh](../tests/previous.sh). The script extracts each commit’s driver, conformance tests, fixtures and JavaScript tests into a temporary directory. It builds the old native consumer with the current Bazel target and runs the old JavaScript tests with the current adapter and binary. A source archive alone lacks the Git history for this check. These tests cover the API calls and expectations exercised by those consumers. They make no binary compatibility guarantee across versions.

## Supported native toolchains

The RC targets x86-64 Linux with AVX2. Use the [Rattle checkout](https://github.com/relationalproof/rattle/tree/5584ef617bb750a2ec46247d2822e75f1314264c) pinned in CI and the [compiler built from 3237c1496](https://github.com/Abreto/rattle-prebuilt/releases/tag/build-3237c1496). The compiler binary and Rattle library checkout have separate identities. The [native workflow](../.github/workflows/native.yml) checks the compiler archive, compiler executable and Bazel executable against pinned SHA-256 values.

| Bazel | Runner | Coverage |
|---|---|---|
| 9.3.1 | Ubuntu 24.04 | Release reference. Full native checks, two consumer baselines, temporary Bzlmod registry, cross-backend comparison, proof mutations, benchmark and evidence export |
| 9.3.1 | Ubuntu 22.04 | Independent example rebuild, evidence validation and cross-runner comparison |
| 9.3.0 | Ubuntu 24.04 | Compatibility check via `./check.sh`, including theorems, unit tests, conformance, stream mutations and status example |

Support is limited to these tested combinations and scopes. Repeat the matrix when updating either tool. The prebuilt compiler remains part of the trusted build environment.

## Cross-runner reproducibility

The native workflow builds the status example on fresh x86-64 Ubuntu 24.04 and 22.04 runners. Both use the same source commit, Rattle checkout, compiler and Bazel. To repeat the comparison at the tested commit, download and unpack the two workflow artifacts into separate directories, keeping each inner ZIP intact.

```sh
python3 tests/native_evidence.py --compare native/native-evidence.zip rebuild/native-evidence.zip
```

The command verifies each bundle against HEAD, checks that toolchain identifiers match and compares SHA-256 for the library theorem, typing, bodies, linked status executable and its verdict. ZIP compression and timestamps can vary. This check covers the pinned build on two Linux images. Independent third-party reproduction, other architectures and Wasm builds require separate evidence.

## Coverage gates

| Build | Required lines | Required functions | Additional threshold |
|---|---:|---:|---|
| Shared implementation, rustc and LLVM | 99% | 100% | 97% regions |
| Rust bridge on the host, LLVM | 99% | 100% | 97% regions |
| JavaScript protocol adapter, Node.js | 99% | 100% | 95% branches |

[tests/coverage.sh](../tests/coverage.sh) uses Rust 2024 with matching LLVM tools. [The compatibility step](../tests/compat.sh) blanks Rattle annotations in a temporary copy. It substitutes scalar implementations for the eleven native SIMD functions in `lanes.rt` because stable Rust lacks those vector APIs. The rest of the codec, including the 32-symbol and 16-symbol blocks and scalar tail logic, is shared. LLVM measures the Rust version. Native tests check every input byte in every lane and every adjacent pair of valid sextets within each quartet. The script runs unit tests separately and excludes their code, the driver, and toolchain sources from the report. Inspect `build/coverage/report.txt` and `build/coverage/lines.txt`.

The [ARM64 job](../.github/workflows/coverage.yml) runs the actual eleven lane functions on an AArch64 Linux host. Reproduce it with `RUSTUP_TOOLCHAIN=nightly-2026-08-15 tests/portable.sh` after installing that Rust toolchain. The script removes Rattle annotations, enables portable SIMD, runs unit, public, conformance and stream tests, then records seven samples per workload in `build/portable/timings.json`. Compare timings only within the same compiler and host environment. The pinned Rattle compiler runs on x86-64 Linux, so the ARM64 job checks Rust execution only.

```sh
rustup component add llvm-tools-preview
host=$(rustc -vV | awk '/^host:/ {print $2}')
export PATH="$(rustc --print sysroot)/lib/rustlib/$host/bin:$PATH"
tests/coverage.sh
tests/bridge-coverage.sh
```

[wasm/check.sh](../wasm/check.sh) measures the JavaScript adapter with Node.js. [tests/bridge-coverage.sh](../tests/bridge-coverage.sh) instruments [adapter.rs](../wasm/adapter.rs) in a host test build and writes a separate report to `build/bridge-coverage/report.txt`. The integration tests exercise the compiled Wasm exports. Coverage percentages apply only to the instrumented source builds and JavaScript.

## Native benchmarks for v0.9.0

Run `bench/run.sh 100000` to build the optimized whole program and time four in-memory workloads. The argument sets operations per workload. Each line reports the mean nanoseconds per operation for that run and a checksum. Run `bazel-bin/bench/bench 100000` again to repeat without rebuilding.

The table shows the median of seven runs on Linux x86-64, AMD Ryzen AI Max+ 395, with the compiler pinned in CI. The benchmark excludes process startup and terminal I/O. Results depend on the host and load. CI checks that each workload executes without enforcing timing thresholds.

| Workload | Input | Median ns/op |
|---|---|---:|
| Encode | Working report with an ID, percentage, and message | 63 |
| Decode | The resulting 73-byte ST frame | 123 |
| Scan | The same frame between two plain byte runs | 245 |
| Evict | Clone and insert the next of 257 IDs into a full 256-record store | 448 |

## Native decoder comparison after v1.0.0-rc.1

Run `bench/run.sh 200000` for the original workloads and `bench/run.sh 20000 --decode`
for short, repeated-field and long reports. The extra cases check the decoded
percentage and message length. CI runs both modes as smoke tests.

The table compares the library at `c002057` with `95f9ae5` using the same
`//bench` harness from `5be927b` for both builds. Measurements are median ns/op
over 15 runs alternating which binary ran first, pinned to logical CPU 9 on
Linux x86-64, Ryzen AI Max+ 395, local Rattle checkout `e63b872a8`.
All paired checksums matched. Each call includes framing, validation and owned
message construction. Input construction is outside the timed loop.

| Decode input | Before | After | Time saved |
|---|---:|---:|---:|
| Working report, BEL | 36 | 29 | 19% |
| Working report with two progress fields, BEL | 72 | 55 | 24% |
| 73-byte working report with ID, progress and message, ST | 151 | 110 | 27% |
| Working report with 1,920 bytes of message text, ST | 5,594 | 3,873 | 31% |

Whole-program builds are sensitive to changes in the benchmark itself.
With the original harness from `c002057`, nine runs of the same 73-byte
case measured 140 and 116 ns/op respectively (17% less time).

### Decoder allocations and Store updates

`tests/differential.sh` also runs the [allocation probe](../tests/allocations.rs)
in a separate, single-threaded Rust compatibility process. It counts allocation
calls during `decode_body`. The invalid state and invalid single-symbol text
cases with an ID have a zero-allocation budget. Clearing a named ID allows
one allocation and the working report with an ID and message allows two.
These checks cover the listed inputs and the Rust allocator only. Other
invalid text can require a decode buffer before the error is known.

The decoder borrows the validated ID until it needs an owned result.
The public message can outlive the input. Base64 text needs decoded storage
because its bytes differ from the input.

The native eviction benchmark includes cloning the incoming report. The
Store compares lengths and final bytes before a full ID comparison. It
scans up to 256 live entries. Eviction drops the oldest payload immediately
and advances the start of a contiguous slice. When the skipped prefix reaches
capacity the next eviction compacts it. Refreshes, subtree clears and prompt
or process-exit filtering also compact before editing. The `active` projection
connects that slice to the existing order and lifetime proofs. A successful
report update leaves at most twice the configured capacity in initialized
slots. An error preserves the entire physical store. The
unit test compares the complete slice with a reference list after each
update at capacities 64, 127 and 256.

### Follow-up measurements for 1293ad1

The following medians are from 51 alternating runs per binary on the same
Linux host and compiler checkout as above, pinned to CPU 9. Both builds
used the unchanged benchmark from `99fa809`. Each default workload ran
100,000 times per run and each `--decode` case ran 10,000 times per run.
The per-workload checksums matched in each pair.

| Workload | 99fa809 ns/op | 1293ad1 ns/op |
|---|---:|---:|
| Encode | 53 | 53 |
| Decode, 73-byte report | 109 | 93 |
| Decode, short report | 28 | 27 |
| Decode, repeated fields | 55 | 46 |
| Decode, 1,920 bytes of text | 3,851 | 3,094 |
| Scan | 261 | 250 |
| Evict | 455 | 350 |

The optimized x86-64 build used SIMD for the minimum-byte check. If a body
contains any byte at or below ESC, including a permitted tab, the decoder
also scans for the exact forbidden controls. The timed reports above take
the fast path. The fallback is covered by unit and mutation tests.

### Windowed Store and decoder measurements for 84011a3

The same Linux host and local Rattle checkout ran both binaries from
`5c21daf` and `84011a3` with the unchanged native benchmark. The table shows
median ns/op across 51 alternating pairs pinned to logical CPU 14. The
default workloads used 100,000 operations per run and `--decode` used
10,000. All paired checksums matched. A separate run on CPU 9 encountered
contention during the extra decode cases and measured 4,884 and 2,683 ns
for the long case. Timings depend on host load.

| Workload | 5c21daf | 84011a3 |
|---|---:|---:|
| Encode | 54 | 52 |
| Decode, 73-byte report | 95 | 79 |
| Decode, short report | 27 | 25 |
| Decode, repeated fields | 46 | 37 |
| Decode, 1,920 bytes of text | 3,174 | 1,887 |
| Scan | 254 | 237 |
| Evict | 363 | 181 |

Report processing now checks known field names and assigns accepted values
in one step. Length limits still apply before an invalid value is ignored.
Long wire values use a vectorizable alphabet check from 32 bytes onward.
Decoded printable ASCII uses minimum and maximum byte checks. Other text
still takes the exact control-character path. The Base64 quartet decoder
itself is unchanged.

### Borrowed messages

The native [decoder](../osc7501/src/decode.rt) exposes `decode_ref`.
Its contract maps a successful view to the same message and terminator as
the owned specification and preserves exact errors. IDs and app names borrow
the frame. Title and message own their decoded text. Call `into_owned()`
to retain a message beyond the frame lifetime.

Run `bench/borrowed/check.sh` for allocation checks in the Rust compatibility
build. These measurements apply to that build. The native proof covers
values and errors.

The differential workflow compares converted messages and exact errors
with the owned decoder for 145 fixture bodies, both terminators and both
directions. The probe verifies that ID and app point inside the frame,
with zero allocations for the tested ID/app report and at most one for the
73-byte report. It also watches the oldest message allocation across
Store compactions to check immediate release.

### Store index and report scanning at 598c091

The unchanged native benchmark ran on Linux (Ryzen AI Max+ 395, local
Rattle `e63b872a8`). These are medians in ns/op from 51 alternating pairs
on logical CPU 9, with 100,000 operations per default workload and 10,000
per `--decode` workload. All paired checksums matched.

| Workload | d81ef4a | 598c091 |
|---|---:|---:|
| Encode | 53 | 53 |
| Decode, 73-byte report | 80 | 79 |
| Decode, short report | 25 | 25 |
| Decode, repeated fields | 37 | 37 |
| Decode, 1,920 bytes of text | 1,879 | 1,354 |
| Scan | 237 | 226 |
| Evict | 182 | 41 |

Eviction cycles through 257 distinct IDs in a 256-row store. Tag scans
and front removal remain linear. IDs with the same last three bytes can
require a full lookup. Long reports benefit from skipping 128-byte blocks
without a colon. The Base64 quartet implementation remains unchanged.

The separate `bench/borrowed/run.sh 100000` executable measured 85 ns
for `decode` and 71 ns for `decode_ref` on the same 73-byte frame
(medians of 51 runs on CPU 9, owned first). Compare within each executable.
Whole-program optimization can change timings across binaries.

### Decoder profiling and CI measurements

Run `bench/stages.sh 100000` to measure individual functions in an optimized
Rust compatibility build. The harness uses opaque inputs and consumes each
result. Costs overlap because collection calls the ID and value checks, and
text decoding calls Base64. For a 4,002-byte body with a long decimal in
the done state, skipping unused conversion reduced the median from 2,771
to 324 ns/op (nine runs of 10,000 operations, CPU 13). This input exercises
a specific state policy.

On the same Linux host and Rattle checkout as above, 51 alternating pairs
on CPU 13 compared `c5315d5` and `f05685f` with matching checksums and
the previous operation counts. The 73-byte report measured 78 and 77 ns,
and the long report 1,354 and 1,337 ns. In the separate borrowed benchmark,
`decode_ref` measured 71 and 72 ns. Treat small differences as noise.
The allocation probe also checks that converting a view moves the original
title and message buffers without allocating again when ID and app are absent.

Run these commands to reproduce the Native Rattle job summary locally.

```sh
bench/run.sh 1000
bench/borrowed/run.sh 1000
bench/simd/run.sh 1000
python3 bench/test_track.py
python3 bench/track.py
```

The [summary script](../bench/track.py) reports the range and median of
seven runs per workload. Missing rows, wrong operation counts and checksum
changes fail the check. Compare timing trends on similar machines. There
is no wall-clock threshold on shared runners.

CI publishes the raw samples and commit as `timings.json` in the `timings`
artifact. When the most recent successful main push has that artifact,
the summary compares median times for matching workload names, operation
counts and checksums. The first run establishes the baseline. To compare
two local builds, run `python3 bench/track.py --save before.json` on the
first build and `python3 bench/track.py --baseline before.json --save after.json`
after rebuilding the three native executables.

The ARM64 job records historical timings in `arm64-rust-timings` and
a separate same-runner comparison in `arm64-rust-paired-timings`.
Use the paired results to assess changes because runner speed can vary.
Run `RUSTUP_TOOLCHAIN=nightly-2026-08-15 tests/portable.sh '' HEAD^`
on Linux to compare against the parent with the current benchmark sources.
Replace the empty first argument with a previous portable run's JSON
to include the historical comparison. Both paired jobs use the same
CPU affinity, alternating order, checksum checks and warning thresholds.

On a main push or pull request, the native verify job also uploads
`paired-timings`. It builds the previous main commit or PR base against
the same benchmark sources and toolchain as the candidate. Both binaries
run on one logical CPU. For manual main runs the baseline is the first
parent. CI marks a workload `REVIEW` in the artifact and emits a warning
when the median time increases by at least 5% and the candidate is slower
in at least 75% of pairs. Ties count toward the total. At least 20 pairs
are required. These thresholds flag results for investigation and do
not establish statistical significance. Timing warnings are informational.
A build failure, invalid output or mismatched checksum fails verification.

Run `bench/compare.sh 635948e` from a clean checkout on Linux to repeat
this check against a specific revision. The script selects the first CPU
in its affinity mask. To select a particular available CPU and change
the pair count, run `taskset -c 14 bench/compare.sh 635948e --pairs 21`.
The baseline must be available in local Git history and support the
current benchmark API.

To compare binaries you built separately, run `bench/run.sh 1000` and
`bench/borrowed/run.sh 1000` at each revision. Save both executables
outside the Bazel output tree before changing revisions. For example,
after building the first revision, run

```sh
mkdir -p build/before/borrowed
cp bazel-bin/bench/bench build/before/
cp bazel-bin/bench/borrowed/borrowed build/before/borrowed/
```

After building the second revision, run
`taskset -c 14 python3 bench/paired.py build/before bazel-bin/bench`
with an available idle CPU. The [paired runner](../bench/paired.py)
alternates execution order, checks every operation count and checksum,
and reports median times and how often the second binary finished
faster. Ties count as neither faster nor slower. The default is 51 pairs.

### Experimental SIMD scope

The [separate native executable](../bench/simd/src/main.rs) decodes 160
full blocks of 16 symbols to 1,920 bytes. On CPU 13 its scalar reference
and SIMD implementation measured 999 and 332 ns/op (seven runs, 10,000
operations each). Both include output allocation. Neither includes framing,
padding, partial groups, UTF-8 validation or field handling. The public
decoder uses a separately verified SIMD implementation and scalar tails.

Before timing, the executable compares all 256 byte values at each of 16
positions and all 4,096 pairs of valid symbols at each of 12 adjacent
positions within quartets. The [packed_join theorem](../osc7501/specs/Base64.antt)
proves the arithmetic for four valid sextets. The experiment’s own byte shuffles, masks and loads are covered by runtime comparisons only.

### Public decoder with verified native SIMD

The same Linux host and local compiler as above ran 51 alternating pairs on
logical CPU 14. The original benchmark used 100,000 operations per default
workload and 10,000 for each extra report. All paired checksums matched.
Times below are median ns/op.

| Workload | 47df21a | 3a2804e |
|---|---:|---:|
| Encode | 53 | 53 |
| Decode, 73 bytes | 78 | 70 |
| Decode, short report | 25 | 25 |
| Decode, repeated fields | 37 | 34 |
| Decode, 1,920 bytes of text | 1,331 | 919 |
| Scan | 228 | 222 |
| Evict | 41 | 41 |

The separate borrowed executable ran 100,000 operations per workload in
each of 51 alternating pairs. Owned decode measured 84 and 75 ns, and
borrowed decode measured 71 and 63 ns. Both paths share the verified
16-symbol decoder, the first-colon search and the wire alphabet check
for values of at least 16 bytes. Short final groups retain scalar padding
and unused-bit checks.

### Combined delimiter search and packed byte shuffle

On the same Linux host (Ryzen AI Max+ 395, local Rattle e63b872a8), the
51-pair protocol above gave the following medians in ns/op on CPU 14.
Both executables alternated run order. Every operation count and checksum
matched within each pair.

| Workload | 73ee5fd | 3f4b8a9 |
|---|---:|---:|
| Encode | 54 | 54 |
| Decode, 73 bytes | 71 | 66 |
| Decode, short report | 26 | 27 |
| Decode, repeated fields | 35 | 34 |
| Decode, 1,920 bytes of text | 943 | 503 |
| Scan | 225 | 219 |
| Evict | 42 | 42 |
| Borrowed benchmark, owned | 77 | 75 |
| Borrowed benchmark, borrowed | 65 | 61 |

The largest change came from shuffling four packed words directly into
twelve bytes. Short reports showed no speedup. A separate 31-pair trial
that combined printable ASCII checks with block decoding increased the
long median from 505 to 530 ns/op, so the text check remains separate.

For a single Base64 group the decoder validates the symbols and unused
bits before allocating. The [allocation probe](../tests/allocations.rs)
checks one allocation for valid messages of one, two and three bytes,
and zero for invalid `AB==`, `AAB=` and `A_AA` in otherwise valid reports.

### Short fields, in-place collection and 32-symbol classification

The [paired runner](../bench/paired.py) measured 51 pairs on logical CPU 14
of the same Linux host using Rattle e63b872a8. The baseline used the same
executables as the preceding comparison's final build. Medians vary between
sessions, so each row compares the two builds within this run. All checksums
and operation counts matched.

| Workload | d7be579 ns/op | bc6ae27 ns/op | Faster pairs |
|---|---:|---:|---:|
| Encode | 52 | 52 | 4/51 |
| Decode, 73 bytes | 64 | 62 | 44/51 |
| Decode, short report | 26 | 19 | 51/51 |
| Decode, repeated fields | 33 | 29 | 50/51 |
| Decode, 1,920 bytes of text | 486 | 418 | 50/51 |
| Scan | 211 | 210 | 27/51 |
| Evict | 40 | 40 | 11/51 |
| Borrowed benchmark, owned | 72 | 69 | 47/51 |
| Borrowed benchmark, borrowed | 58 | 56 | 48/51 |

Eight-lane searches handle inputs of 8–15 bytes. The parser fills empty
borrowed slots in the caller and returns an error before consuming any
partial result. In the local x86-64 executable the stack reservation for
`body_ref` fell from 424 to 312 bytes. This is a compiler observation.

For every 32 symbols the decoder classifies all lanes together, validates
and packs each half, then appends 24 bytes. The 16-symbol path handles a
remaining full block before the scalar tail. Tests compare all 256 input
bytes at each of the 32 positions against the scalar classifier and check
rejection of invalid symbols in both halves. Negative proof cases change
the digit offset and duplicate the first half of the decoded payload.

### Eight-word packing and short text checks

The same Linux host and local Rattle e63b872a8 ran 51 alternating pairs
on logical CPU 14. Both revisions used identical benchmark sources.
All operation counts and checksums matched. The last column counts
pairs where the candidate had a strictly lower time.

| Workload | 635948e ns/op | 430555a ns/op | Faster pairs |
|---|---:|---:|---:|
| Encode | 53 | 49 | 49/51 |
| Decode, 73 bytes | 62 | 57 | 51/51 |
| Decode, short report | 20 | 20 | 12/51 |
| Decode, repeated fields | 29 | 28 | 19/51 |
| Decode, 1,920 bytes of text | 418 | 357 | 49/51 |
| Scan | 211 | 203 | 48/51 |
| Evict | 40 | 41 | 2/51 |
| Borrowed benchmark, owned | 69 | 67 | 48/51 |
| Borrowed benchmark, borrowed | 56 | 50 | 51/51 |

The 32-symbol path now packs eight words in one vector before the two
byte shuffles. Tests vary every adjacent symbol pair within a quartet
at all 12 positions in a 16-symbol block and all 24 positions in a
32-symbol block. A negative proof check substitutes the high half of
the packed words for the low half.

For strings of 8–16 bytes the text check can accept printable ASCII
after testing the first and last eight bytes. UTF-8 validation still
runs on decoded text. If either window contains a byte outside 32–126,
the full single-line check handles the string. Tests cover all 256
byte values in each lane and move C0, DEL and two-byte C1 sequences
across both windows and the adjacent scalar lengths.

The 1 ns increase for eviction merits tracking. The repeated-field median
also moved by 1 ns, but fewer than half the pairs were faster. The public
decoder and borrowed benchmarks are separate whole-program builds.

### Shared ASCII checks and eight-word compaction

The earlier CI comparison measured 43 to 46 ns/op for short reports.
To investigate, we rebuilt 635948e, dc90df9, 16d69b3, 9474dff and
65712f1 with the CI compiler (Rattle 3237c1496). In 51 randomized
rounds pinned to CPU 14 on a Ryzen AI Max+ 395, all five builds had
a median and both quartiles of 20 ns/op. This did not reproduce the
slowdown or identify a responsible commit. Sharing the ASCII check
with the framing parser at 91affbf brought the local median to 18 ns/op.

The following comparison used 51 pairs on the same core with
`bench/paired.py`. The baseline executables from the pinned compiler
matched the local Rattle e63b872a8 builds byte for byte. The candidate
used e63b872a8. Ties count toward the total only.

| Workload | 65712f1 ns/op | 212423a ns/op | Faster pairs | Slower pairs |
|---|---:|---:|---:|---:|
| Encode | 49 | 49 | 11/51 | 15/51 |
| Decode, 73 bytes | 57 | 54 | 51/51 | 0/51 |
| Decode, short report | 20 | 17 | 50/51 | 0/51 |
| Decode, repeated fields | 28 | 26 | 48/51 | 1/51 |
| Decode, 1,920 bytes of text | 358 | 334 | 51/51 | 0/51 |
| Scan | 204 | 198 | 49/51 | 1/51 |
| Evict | 41 | 41 | 18/51 | 13/51 |
| Borrowed benchmark, owned | 67 | 63 | 49/51 | 1/51 |
| Borrowed benchmark, borrowed | 50 | 46 | 48/51 | 2/51 |

Tests exercise all 256 byte values at field edges and at every
position for lengths 7 through 17. Negative proof checks include
skipping a leading space and selecting the wrong half of the packed
words. The 32-symbol path checks both halves before writing the output.

### Field application and single-state reports

On a Ryzen AI Max+ 395, 51 alternating pairs on CPU 14 with Rattle
`e63b872a8` gave the following medians. The two public decoder suites
are separate builds. The long report changed by just 1 ns,
which gives little evidence of a speedup.

| Workload | a2b7256 ns/op | b6bde0d ns/op | Faster pairs | Slower pairs |
|---|---:|---:|---:|---:|
| Encode | 50 | 50 | 25/51 | 8/51 |
| Decode, 73 bytes | 54 | 52 | 45/51 | 4/51 |
| Decode, short report | 17 | 11 | 51/51 | 0/51 |
| Decode, repeated fields | 26 | 25 | 46/51 | 1/51 |
| Decode, 1,920 bytes of text | 334 | 333 | 33/51 | 9/51 |
| Scan | 199 | 195 | 48/51 | 2/51 |
| Evict | 41 | 36 | 51/51 | 0/51 |
| Borrowed benchmark, owned | 63 | 61 | 33/51 | 6/51 |
| Borrowed benchmark, borrowed | 46 | 43 | 48/51 | 3/51 |

After framing and direction checks, an exact canonical state field
can bypass collection. The `state_only` lemma in [Lib.antt](../osc7501/proofs/Lib.antt)
evaluates the existing report specification for all five states.
The implementation checks the entire body against each literal.
Whitespace, additional fields, malformed values and clears still use
the general parser. Tests exercise both terminators, borrowed and owned
results, the opposite direction and near matches.

The general parser inlines field application and checks lowercase
letters first in ID and app validation. The wide Base64 loop borrows
the two halves of each digit and packed vector for the proof, removing
four temporary arrays. Negative checks substitute the wrong half at
both the proof and output steps.

Store tags now read at most three trailing bytes. The `tag_tail` lemma
proves equality to the previous recurrence over the entire ID. Tests
compare that recurrence for lengths 0 through 128 and exercise collisions.
A negative proof test truncates the suffix to two bytes. The store still
checks the full ID when a tag matches.
