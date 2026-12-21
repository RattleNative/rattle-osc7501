# Verification and testing in v0.9.0

## What Rattle checks

Run `./check.sh` with the compiler and Bazel described in the [native workflow](../.github/workflows/native.yml). The build checks the library, its unit tests, a separate consumer, and the status example. Set `BAZEL_JOBS=1` on memory-constrained machines.

| Area | Checked property | Scope |
|---|---|---|
| [Paths and progress](../osc7501/src/lib.rt) | Explicit ID grammar, subtree membership, decimal parsing and printing, and percentage recovery for 0 through 100 | Total functions and [AnTT definitions](../osc7501/specs/Lib.antt) |
| [Base64 blocks](../osc7501/src/base64.rt) | Alphabet mapping, sextet bounds, split and join, including rejection of out-of-range sextets | Total functions and [block inverses](../osc7501/specs/Base64.antt) |
| Base64 lists | Recovering the unpadded encoding of any finite byte list returns that list, including either partial tail | Structural induction in the AnTT model. The padding, UTF-8, and text validation loops have runtime tests. |
| Canonical report length | With up to 72 bytes of fixed syntax and bounded fields, the modeled padded output fits in 3,220 bytes | Arithmetic bound and an executable example using all maximum lengths. The fixed overhead comes from the wire grammar. |
| [Record changes](../osc7501/src/records.rt) | Lookup by ID, exact replacement or oldest eviction on success, capacity bound, and unchanged rows on a returned error | Postconditions on the record operations using the [store model](../osc7501/specs/Store.antt) and [loop invariants](../osc7501/proofs/Invariants.antt) |
| Clearing and lifetime | Exact surviving rows in order and nonincreasing length, including optional idle removal | Record filters called by the store |
| App resolution | The longest matching ancestor path with an app wins, including the record itself and the root | Resolution over the current ordered rows |
| [Streams](../osc7501/specs/Stream.antt) | Running a deterministic byte transition on concatenated input is equivalent to threading state and appending the two traces. The implementation's byte counter saturates at 4,089. | The trace theorem is generic. Tests connect chunking behavior to the concrete scanner, including adjacent byte runs and EOF. |

Only functions marked `#[total]` carry the additional totality claim. The store contracts describe returned results. There is no end-to-end proof that the complete parser, writer, scanner, and public store wrapper implement every rule of revision 0.4. Compiler backends, the JavaScript adapter, and the host application are outside the proof boundary. Rattle is a [research preview](https://github.com/anthropics/rattle#security-considerations).

After a successful build, run `python3 tests/proofs.py`. It creates temporary Bazel packages and checks that an incorrect Base64 theorem, a shifted stream limit, and a reversed idle policy each fail with the expected proof diagnostic. A missing compiler or an unrelated build failure fails this test.

## Runtime checks

- The native suite runs 20 unit tests and the public API tests in [tests/driver](../tests/driver/src/public.rs). Typed, invalid inputs must leave the store unchanged.
- [Conformance](../tests/conformance.py) exercises all 145 parser, 21 scanner, and 19 store cases from the [pinned fixtures](../tests/fixtures/README.md). The suite also checks text boundaries, malformed UTF-8, control characters, and 3,600 store operations against a separate Python model.
- [Stream mutations](../tests/driver/src/fuzz.rs) compare whole-buffer, byte-at-a-time, and pseudorandom chunks in both directions. They normalize adjacent passthrough runs, check EOF, and exercise both terminators. An expanded reply can exceed the frame limit when defaults become explicit.
- [Wasm tests](../tests/wasm.mjs) run the same 185 vectors against the compiled module along with input validation, instance isolation, byte preservation across internal windows, and memory growth. The optional direct Rattle field build has [separate grammar checks](../tests/fields.mjs).

The default run uses 10,000 deterministic seeds. Run a longer campaign, isolate a seed, or replay raw bytes after building the driver.

```sh
FUZZ_CASES=100000 ./check.sh
bazel-bin/tests/driver/driver fuzz 1234 1 < /dev/null
bazel-bin/tests/driver/driver replay < sample.bin
```

## Coverage gates

| Build | Required lines | Required functions | Additional threshold |
|---|---:|---:|---|
| Shared implementation, rustc and LLVM | 99% | 100% | 97% regions |
| JavaScript protocol adapter, Node.js | 99% | 100% | 95% branches |

[tests/coverage.sh](../tests/coverage.sh) uses Rust 2024 with matching LLVM tools. [The compatibility step](../tests/compat.sh) blanks the Rattle annotations in a temporary copy and preserves source line numbers. The measured executable imports the production library. The script runs unit tests separately and excludes their code, the driver, and toolchain sources from the report. Inspect `build/coverage/report.txt` and `build/coverage/lines.txt`.

```sh
rustup component add llvm-tools-preview
host=$(rustc -vV | awk '/^host:/ {print $2}')
export PATH="$(rustc --print sysroot)/lib/rustlib/$host/bin:$PATH"
tests/coverage.sh
```

[wasm/check.sh](../wasm/check.sh) measures the JavaScript adapter with Node.js. Neither coverage number measures native Rattle machine code, formal proofs, or the Rust-to-Wasm bridge. The Wasm integration tests execute the bridge.

## Native benchmarks

Run `bench/run.sh 100000` to build the optimized whole program and time four in-memory workloads. The argument sets operations per workload. Each line reports the mean nanoseconds per operation for that run and a checksum. Run `bazel-bin/bench/bench 100000` again to repeat without rebuilding.

The table shows the median of seven runs on Linux x86-64, AMD Ryzen AI Max+ 395, with the compiler pinned in CI. The benchmark excludes process startup and terminal I/O. Results depend on the host and load. CI checks that each workload executes without enforcing timing thresholds.

| Workload | Input | Median ns/op |
|---|---|---:|
| Encode | Working report with an ID, percentage, and message | 63 |
| Decode | The resulting 73-byte ST frame | 123 |
| Scan | The same frame between two plain byte runs | 245 |
| Evict | Clone and insert the next of 257 IDs into a full 256-record store | 448 |
