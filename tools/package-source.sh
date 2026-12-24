#!/usr/bin/env bash
# Package a release tag, or HEAD for a CI preview.
set -euo pipefail
cd "$(dirname "$0")/.."

if [[ $# != 1 || ! $1 =~ ^(HEAD|v[0-9]+\.[0-9]+\.[0-9]+)$ ]]; then
    echo "Usage: $0 HEAD|vMAJOR.MINOR.PATCH" >&2
    exit 1
fi
ref=HEAD
if [[ $1 != HEAD ]]; then
    ref="refs/tags/$1"
fi
commit=$(git rev-parse --verify "$ref^{commit}")
version=$(git show "$commit:MODULE.bazel" |
    sed -nE 's/^module\(name = "rattle_osc7501", version = "([0-9]+\.[0-9]+\.[0-9]+)"\)$/\1/p')
if [[ ! $version =~ ^[0-9]+\.[0-9]+\.[0-9]+$ || ( $1 != HEAD && $1 != "v$version" ) ]]; then
    echo "Expected rattle_osc7501 and a matching version in $ref:MODULE.bazel" >&2
    exit 1
fi

prefix="rattle_osc7501-$version"
archive="$prefix.tar.gz"
out="build/source/$1"
mkdir -p "$out"
tmp=$(mktemp -d "$out/.package.XXXXXXXX")
trap 'rm -rf "$tmp"' EXIT
git archive --format=tar --prefix="$prefix/" "$commit" | gzip -n > "$tmp/$archive"
(
    cd "$tmp"
    sha256sum "$archive" > "$archive.sha256"
)
mv "$tmp/$archive" "$tmp/$archive.sha256" "$out/"
echo "Packaged $commit in $out/$archive"
