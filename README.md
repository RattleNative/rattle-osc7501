# rattle-osc7501

A Rattle library for the [Program Status Protocol, revision 0.4](https://www.superlogical.com/rex/docs/build/program-status).

## Validate an ID

Depend on `//osc7501` and call `osc7501::valid_id(b"build/test")` for an explicit ID. An omitted ID addresses the root. An explicit empty ID is invalid.

The [AnTT model](osc7501/specs/Lib.antt) specifies the ASCII character set, a 128-byte limit, up to eight path segments, and one to 32 bytes per segment. The [loop invariant](osc7501/proofs/Invariants.antt) connects the remaining input to the result for the original ID.

## Build

Use x86-64 Linux and a sibling [Rattle checkout](https://github.com/relationalproof/rattle/tree/5584ef617bb750a2ec46247d2822e75f1314264c) with its compiler already bootstrapped. Run `../rattle/rattle/build/bazel build //osc7501` from this directory.

Run `./check.sh` with a sibling [rattle-wasm](https://github.com/relationalproof/rattle-wasm) SDK and Node.js to compare the Wasm ID validator with a separate JavaScript grammar. The Rattle proof does not cover the Wasm backend or JavaScript adapter.
