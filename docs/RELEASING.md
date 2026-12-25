# Source releases

Use the Git tag that matches the version in `MODULE.bazel`. The source workflow
checks a preview on pull requests and main. On a new version tag it also saves
the tarball and checksum as a workflow artifact. Publication is manual.

## Package a tag locally

Run from the repository root with Bash, Git, gzip and GNU coreutils. This also
works for tags created before the workflow was added.

```bash
tools/package-source.sh v0.10.0
cd build/source/v0.10.0
sha256sum -c rattle_osc7501-0.10.0.tar.gz.sha256
```

The script reads the tagged commit, including both licenses and the test
fixtures. Local edits and build outputs are excluded. Use `tools/package-source.sh HEAD`
for a preview under `build/source/HEAD`. Only publish a tagged build.

## Test the archive from a separate Bazel project

With the [Rattle checkout and compiler](../README.md#use-the-library-in-another-bazel-module)
ready, run these commands from the repository root.

```bash
tools/package-source.sh HEAD
python3 tests/consumer.py build/source/HEAD/rattle_osc7501-0.10.0.tar.gz
```

Pass the tagged tarball instead to check a release candidate. The test creates
a temporary index registry and a fresh consumer module. It checks the archive
URL and integrity reported by `bazel mod show_repo`, then builds and runs the
packaged status example against `@rattle_osc7501//osc7501`. Only the Rattle
toolchain uses a local override. Bazel can fetch other dependencies from the
Bazel Central Registry. Set `BAZEL_JOBS` to limit parallelism.

## Check native evidence

The Native Rattle workflow runs on pull requests, main and version tags. Wait
for both the verification and consumer jobs on the tag. Download the artifact
named `native-<commit>` from that run. From the tagged checkout, check the
inner ZIP and retain it as a release asset.

```bash
python3 tests/native_evidence.py --verify native-evidence.zip
```

The manifest records the source and Rattle commits, compiler and Bazel digests,
and the SHA-256 of each artifact. Verification reads the ZIP without executing
the downloaded status example. It checks consistency with HEAD and the stored
hashes. Check the release checksum separately. To rerun the proof, use the
toolchain pinned in the native workflow, run `./check.sh` and then run
`python3 tests/native_evidence.py --export build/native-evidence.zip`.

## Prepare GitHub Release assets

Use the inner `.tar.gz` file from the workflow artifact or the local build.
Keep the Wasm ZIP and include all three archives in one `SHA256SUMS` manifest.
Build the Wasm ZIP for the same commit. Include the full protocol artifact
from the WebAssembly job, the compact direct SDK module, both JavaScript
adapters, the fixtures and test scripts, and dependency licenses. Run both
test suites from the unpacked ZIP before publishing.

```bash
node tests/wasm.mjs
node tests/fields.mjs tests/fixtures/parse.json
```

From the directory containing all three release archives, run the following commands.

```bash
sha256sum native-evidence.zip rattle-osc7501-v0.10.0-wasm.zip rattle_osc7501-0.10.0.tar.gz > SHA256SUMS
sha256sum -c SHA256SUMS
```

Attach all three archives and the manifest to the matching GitHub pre-release.
Download the public assets and check the manifest again. Keep the published
tarball unchanged. Compression tools can produce different bytes for the same
source tree.

## Registry integration

For v0.10.0, set `strip_prefix` to `rattle_osc7501-0.10.0` and use the release
asset URL for the tarball. Compute Bazel's integrity value from the exact
file being published.

```bash
printf 'sha256-'
openssl dgst -sha256 -binary rattle_osc7501-0.10.0.tar.gz | openssl base64 -A
printf '\n'
```

Consumers still need to configure the Rattle toolchain in the root module.
See the [Bazel example](../README.md#use-the-library-in-another-bazel-module).
