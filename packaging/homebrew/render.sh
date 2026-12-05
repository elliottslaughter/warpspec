#!/bin/sh
# Renders the Homebrew formula for a release from warpspec.rb.in and the release's
# SHA256SUMS.txt, printing it on stdout:
#
#   packaging/homebrew/render.sh v0.3.0 SHA256SUMS.txt > Formula/warpspec.rb
#
# Without a checksum file it downloads the release's. Every archive the formula names must be
# listed, or it fails without printing anything
set -eu

if [ $# -lt 1 ] || [ $# -gt 2 ]; then
    echo "usage: render.sh TAG [SHA256SUMS.txt]" >&2
    exit 2
fi
tag=$1
version=${tag#v}
dir=$(cd "$(dirname "$0")" && pwd)

# the version goes into Ruby strings, URLs and a sed replacement, so only a whole release
# version passes: MAJOR.MINOR.PATCH with an optional -PRERELEASE of [0-9A-Za-z.-]. grep -x
# matches line by line, so a tag with a newline is refused first
nl='
'
case "$tag" in
    *"$nl"*)
        echo "render.sh: the tag holds a newline" >&2
        exit 1
        ;;
esac
if ! printf '%s\n' "$version" | grep -Eqx '(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)(-[0-9A-Za-z-]+(\.[0-9A-Za-z-]+)*)?'; then
    echo "render.sh: $tag is not a release tag such as v0.3.0 or v0.3.0-rc.1" >&2
    exit 1
fi

td=$(mktemp -d)
trap 'rm -rf "$td"' EXIT
if [ $# -eq 2 ]; then
    sums=$2
else
    sums=$td/SHA256SUMS.txt
    curl -fsSL "https://github.com/praveenperera/warpspec/releases/download/v$version/SHA256SUMS.txt" -o "$sums"
fi

formula=$(cat "$dir/warpspec.rb.in")
formula=$(printf '%s\n' "$formula" | sed "s/@VERSION@/$version/g")
for target in aarch64-apple-darwin x86_64-apple-darwin aarch64-unknown-linux-gnu x86_64-unknown-linux-gnu; do
    archive="warpspec-v$version-$target.tar.gz"
    # sha256sum lines, "<hash>  <file>" or "<hash> *<file>" in binary mode, and nothing more,
    # as warpspec upgrade reads them
    sha=$(awk -v f="$archive" 'NF == 2 && ($2 == f || $2 == "*" f) { print $1 }' "$sums")
    case "$sha" in
        "" | *[!0-9a-f]*) sha="" ;;
    esac
    if [ "${#sha}" -ne 64 ]; then
        echo "render.sh: $sums lists no single SHA-256 for $archive" >&2
        exit 1
    fi
    key=$(printf '%s' "$target" | tr 'a-z-' 'A-Z_')
    formula=$(printf '%s\n' "$formula" | sed "s/@SHA256_${key}@/$sha/")
done
printf '%s\n' "$formula"
