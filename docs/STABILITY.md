# 1.0 compatibility policy and readiness checklist

Use this checklist to review a proposed stable release. The project currently targets Program Status Protocol revision 0.4 and remains pre-1.0.

## Automated checks in main

- [x] Resolve the source archive from an independent Bazel module and run a consumer through the public target.
- [x] Build the v0.11.0 and v0.12.0 native drivers against the candidate. Run each release’s fixtures and JavaScript suite with the candidate libraries.
- [x] Compare the native API snapshot, JavaScript data shapes and 24 fixed wire frames against the [v0.12.0 baselines](VERIFICATION.md#compatibility-baselines).
- [x] Check explicit public function postconditions and exercise the two trait defaults.
- [x] Compare the native example and library evidence across two Linux runner images.
- [x] Compare native, Rust and Wasm observations in both directions, including exact error codes and re-encoded frames.
- [x] Check the codec, scanner and Store proofs, require specific failures on deliberate mutations and verify the native example against its verdict.
- [x] Run separate coverage gates for shared source, the host bridge and the JavaScript adapter.

See the [verification report](VERIFICATION.md) for reproduction steps and scope. Recheck all workflows for the exact release commit.

## Compatibility scope from 1.0

This policy takes effect with 1.0.0. During 0.x, pin an exact release and review the release notes before upgrading. The v0.12.0 tests establish a comparison point for reviewing changes before 1.0.

| Surface | Commitments |
|---|---|
| Bazel and native Rattle | Keep the module `rattle_osc7501`, target `@rattle_osc7501//osc7501`, [crate exports](../osc7501/src/lib.rt), public fields, methods, enum variants, constants and defaults source-compatible. Review changes that break exhaustive matches. |
| JavaScript | Preserve `createProtocol`, `ProtocolError.code`, [message shapes and operations](../wasm/README.md#data-shapes) and the [field helpers](../wasm/fields.mjs) returned by `createFields`. Ship each adapter with its matching binary. Raw Wasm exports and the bridge request format are internal. |
| Errors | Preserve [native errors](../osc7501/src/model.rt), validation precedence, JavaScript bridge errors and scanner error events. Test whether rejected operations preserve the prior store. |
| Wire and lifetime | Keep revision 0.4 behavior for unknown and duplicate fields, canonical encoding, BEL and ST, stream completion, record order, eviction and lifetime events. Test these against [the verification report](VERIFICATION.md) and previous consumers. |

## Classifying a change

| Version | Changes |
|---|---|
| Patch | Fixes that restore documented behavior, proof and test improvements, or internal changes preserving public behavior. |
| Minor | Backward-compatible additions. An optional operation can qualify if existing callers and data remain valid. Document deprecations and their replacements here. |
| Major | Removing or renaming an API, changing signatures or required fields, breaking exhaustive matches, changing documented error outcomes, or changing existing canonical bytes, defaults or lifetime behavior. |

The version of the library and the revision of the protocol are separate. Preserve revision 0.4 parsing rules for existing calls. Unknown fields still undergo field checks and repeated fields retain the last accepted occurrence. Accepting a noncanonical input does not commit the encoder to reproducing its spelling. For a new revision with different behavior, make the new behavior opt-in within a major series and add fixtures for both revisions.

Before merging a public change, compare the [snapshot and behavior checks](VERIFICATION.md#compatibility-baselines), classify the impact and explain any expected differences. A snapshot addition requires review even if source-compatible. Release notes for a breaking change must name affected calls, show old and new behavior, and give a migration example. Keep the v0.11.0 and v0.12.0 consumers through the 1.0 transition. Starting with 1.0, retain the first release of the current major series and the previous minor release as consumer baselines.

## Decisions before 1.0

- [x] Define the public source and JavaScript surfaces, internal bridge boundary and release classification.
- [x] Define the policy for revisions, canonical encoding, lifetime changes, migrations and consumer retention.
- [ ] Review the final 1.0 declarations and wire fixtures against the last 0.x release and document any migrations.
- [x] Document the [pinned Rattle and Bazel combinations](VERIFICATION.md#supported-native-toolchains), consumer checks and platform assumptions.

## v1.0.0-rc.1 review

The RC keeps the v0.12.0 public declarations, JavaScript data shapes and revision 0.4 canonical frames. No production codec, scanner, store or adapter source changed since that tag. To try the candidate, use the local checkout and change the Bzlmod dependency version to `1.0.0-rc.1`. No application code migration is expected. Recheck the final 1.0 commit before declaring stability.

## Release evidence and external status

- [x] Verify the v1.0.0-rc.1 tagged archives, checksums and native evidence using the [release guide](RELEASING.md).
- [ ] Repeat all release checks on the final 1.0 tag.
- [x] Record which versions the [public registry](https://github.com/papaonlegs/rattle-registry/tree/main/modules/rattle_osc7501) serves. Verify public resolution separately from the temporary registry test.
- [ ] Record any [independent review](https://madewithrattle.com/p/rattle-osc7501) with its exact revision and scope. Keep external assessments separate from CI results.

## Evidence for the current pre-release

[v1.0.0-rc.1](https://github.com/RattleNative/rattle-osc7501/releases/tag/v1.0.0-rc.1) points to [32d46c4](https://github.com/RattleNative/rattle-osc7501/commit/32d46c4a162f7a5198933351346b7b872b454524). The [native workflow](https://github.com/RattleNative/rattle-osc7501/actions/runs/51882589433) reproduced all five outputs on Ubuntu 22.04 and 24.04. The [source archive](https://github.com/RattleNative/rattle-osc7501/actions/runs/51882589403), [Wasm](https://github.com/RattleNative/rattle-osc7501/actions/runs/51882589405) and [coverage](https://github.com/RattleNative/rattle-osc7501/actions/runs/51882589461) workflows passed.

The four public downloads matched the uploaded files. The three archives passed [SHA256SUMS](https://github.com/RattleNative/rattle-osc7501/releases/download/v1.0.0-rc.1/SHA256SUMS). The downloaded Wasm bundle passed the five suites in the release guide. A separate local build using Rattle libraries at `3237c1496` also matched all five artifact hashes in the [native evidence](https://github.com/RattleNative/rattle-osc7501/releases/download/v1.0.0-rc.1/native-evidence.zip).

The [request for independent RC testing](https://github.com/RattleNative/rattle-osc7501/issues/1#issuecomment-8082660213) asks for a clean rebuild and consumer feedback. Review those results and any regressions before deciding whether to publish 1.0.0.

## Earlier releases

- [v0.12.0](https://github.com/RattleNative/rattle-osc7501/releases/tag/v0.12.0) has [tag CI](https://github.com/RattleNative/rattle-osc7501/actions/runs/51732723045), [native evidence](https://github.com/RattleNative/rattle-osc7501/releases/download/v0.12.0/native-evidence.zip) and [checksums](https://github.com/RattleNative/rattle-osc7501/releases/download/v0.12.0/SHA256SUMS). The release uses Bazel 9.3.1 and the Rattle toolchain pinned in the [tag workflow](https://github.com/RattleNative/rattle-osc7501/blob/v0.12.0/.github/workflows/native.yml).
- On 2026-12-25 the public registry listed 0.9.0 and 0.11.0. A separate Bazel project resolved 0.11.0 through the [public registry](../README.md#use-the-public-registry-for-v0110), checked the upstream URL and integrity and ran the example successfully.
- [Registry PR #151](https://github.com/papaonlegs/rattle-registry/pull/151) reports an independent rebuild of **v0.11.0** and a byte comparison of its native artifacts. The [v0.12.0 request](https://github.com/papaonlegs/rattle-registry/pull/151#issuecomment-8057873212) is separate. Check the registry version list before relying on public resolution.
