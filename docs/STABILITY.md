# 1.0 readiness checklist

Use this checklist to review a proposed stable release. The project currently targets Program Status Protocol revision 0.4 and remains pre-1.0.

## Automated checks in main

- [x] Resolve the source archive from an independent Bazel module and run a consumer through the public target.
- [x] Build the v0.11.0 native driver against the candidate. Run its fixtures and JavaScript suite with the candidate libraries.
- [x] Compare native, Rust and Wasm observations in both directions, including exact error codes and re-encoded frames.
- [x] Check the codec, scanner and Store proofs, require specific failures on deliberate mutations and verify the native example against its verdict.
- [x] Run separate coverage gates for shared source, the host bridge and the JavaScript adapter.

See the [verification report](VERIFICATION.md) for reproduction steps and scope. Recheck all workflows for the exact release commit.

## Decisions before 1.0

- [ ] Identify the stable Rattle exports, JavaScript methods, error variants and data shapes. Decide whether raw Wasm exports are public or internal to the paired adapter.
- [ ] Document how protocol revisions, unknown fields, canonical encoding, record lifetime and breaking changes will be handled. Publish migration steps for intentional changes.
- [ ] Choose a supported compiler and Bazel version range. Run consumers on each supported toolchain and document platform assumptions.
- [ ] Choose which earlier versions to retain in the consumer suite. Review API changes beyond the calls exercised by those tests.

## Release evidence and external status

- [ ] Verify the tagged archives, checksums and native evidence using the [release guide](RELEASING.md).
- [ ] Record which versions the [public registry](https://github.com/papaonlegs/rattle-registry/tree/main/modules/rattle_osc7501) serves. Verify public resolution separately from the temporary registry test.
- [ ] Record any [independent review](https://madewithrattle.com/p/rattle-osc7501) with its exact revision and scope. Keep external assessments separate from CI results.
