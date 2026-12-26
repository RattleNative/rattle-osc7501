#!/usr/bin/env bash
# Package a release tag, or HEAD for a CI preview.
set -euo pipefail
cd "$(dirname "$0")/.."

number='(0|[1-9][0-9]*)'
pattern="$number\\.$number\\.$number(-rc\\.[1-9][0-9]*)?"
if [[ $# != 1 || ! $1 =~ ^(HEAD|v$pattern)$ ]]; then
    echo "Usage: $0 HEAD|vMAJOR.MINOR.PATCH[-rc.N]" >&2
    exit 1
fi
ref=HEAD
if [[ $1 != HEAD ]]; then
    ref="refs/tags/$1"
fi
commit=$(git rev-parse --verify "$ref^{commit}")
version=$(git show "$commit:MODULE.bazel" |
    sed -nE 's/^module\(name = "rattle_osc7501", version = "([^"]+)"\)$/\1/p')
if [[ ! $version =~ ^$pattern$ || ( $1 != HEAD && $1 != "v$version" ) ]]; then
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
