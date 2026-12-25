# 1.0 readiness checklist

Use this checklist to review a proposed stable release. The project currently targets Program Status Protocol revision 0.4 and remains pre-1.0.

## Automated checks in main

- [x] Resolve the source archive from an independent Bazel module and run a consumer through the public target.
- [x] Build the v0.11.0 and v0.12.0 native drivers against the candidate. Run each release’s fixtures and JavaScript suite with the candidate libraries.
- [x] Check explicit public function postconditions and exercise the two trait defaults.
- [x] Compare the native example and library evidence across two Linux runner images.
- [x] Compare native, Rust and Wasm observations in both directions, including exact error codes and re-encoded frames.
- [x] Check the codec, scanner and Store proofs, require specific failures on deliberate mutations and verify the native example against its verdict.
- [x] Run separate coverage gates for shared source, the host bridge and the JavaScript adapter.

See the [verification report](VERIFICATION.md) for reproduction steps and scope. Recheck all workflows for the exact release commit.

## Proposed compatibility scope

This proposal describes the APIs to review for 1.0. The current release remains pre-1.0.

| Surface | Candidate commitments |
|---|---|
| Bazel and native Rattle | Keep the module `rattle_osc7501`, target `@rattle_osc7501//osc7501`, [crate exports](../osc7501/src/lib.rt), public fields, methods, enum variants, constants and defaults source-compatible. Review changes that break exhaustive matches. |
| JavaScript | Preserve `createProtocol`, `ProtocolError.code`, [message shapes and operations](../wasm/README.md#data-shapes) and the [field helpers](../wasm/fields.mjs) returned by `createFields`. Ship each adapter with its matching binary. Treat raw Wasm exports as internal pending review. |
| Errors | Review changes to [native errors](../osc7501/src/model.rt), validation precedence, JavaScript bridge errors and scanner error events. Test whether rejected operations preserve the prior store. |
| Wire and lifetime | Keep revision 0.4 behavior for unknown and duplicate fields, canonical encoding, BEL and ST, stream completion, record order, eviction and lifetime events. Test these against [the verification report](VERIFICATION.md) and previous consumers. |

For a new protocol revision, document the behavior that changes and keep a fixture for each old and new outcome. For a breaking change, record affected calls, old and new behavior, and migration examples in the release notes. Keep both current consumer baselines until their replacement is reviewed. A passing consumer suite only covers the calls it exercises.

## Decisions before 1.0

- [ ] Identify the stable Rattle exports, JavaScript methods, error variants and data shapes. Decide whether raw Wasm exports are public or internal to the paired adapter.
- [ ] Document how protocol revisions, unknown fields, canonical encoding, record lifetime and breaking changes will be handled. Publish migration steps for intentional changes.
- [ ] Choose a supported compiler and Bazel version range. Run consumers on each supported toolchain and document platform assumptions.
- [ ] Choose which earlier versions to retain in the consumer suite. Review API changes beyond the calls exercised by those tests.

## Release evidence and external status

- [ ] Verify the tagged archives, checksums and native evidence using the [release guide](RELEASING.md).
- [x] Record which versions the [public registry](https://github.com/papaonlegs/rattle-registry/tree/main/modules/rattle_osc7501) serves. Verify public resolution separately from the temporary registry test.
- [ ] Record any [independent review](https://madewithrattle.com/p/rattle-osc7501) with its exact revision and scope. Keep external assessments separate from CI results.

## Evidence for the current pre-release

- [v0.12.0](https://github.com/RattleNative/rattle-osc7501/releases/tag/v0.12.0) has [tag CI](https://github.com/RattleNative/rattle-osc7501/actions/runs/51732723045), [native evidence](https://github.com/RattleNative/rattle-osc7501/releases/download/v0.12.0/native-evidence.zip) and [checksums](https://github.com/RattleNative/rattle-osc7501/releases/download/v0.12.0/SHA256SUMS). The release uses Bazel 9.3.1 and the Rattle toolchain pinned in the [tag workflow](https://github.com/RattleNative/rattle-osc7501/blob/v0.12.0/.github/workflows/native.yml).
- On 2026-12-25 the public registry listed 0.9.0 and 0.11.0. A separate Bazel project resolved 0.11.0 through the [public registry](../README.md#use-the-public-registry-for-v0110), checked the upstream URL and integrity and ran the example successfully.
- [Registry PR #151](https://github.com/papaonlegs/rattle-registry/pull/151) reports an independent rebuild of **v0.11.0** and a byte comparison of its native artifacts. The [v0.12.0 request](https://github.com/papaonlegs/rattle-registry/pull/151#issuecomment-8057873212) is separate. Check the registry version list before relying on public resolution.
