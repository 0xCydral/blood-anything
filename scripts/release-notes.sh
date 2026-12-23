#!/usr/bin/env bash
# Checks the notes of a release before the tag is taken: they exist, name every file and both installers of this very
# version, and link to its tag. Usage: scripts/release-notes.sh v0.3.0
set -euo pipefail
cd "$(dirname "$0")/.."
tag=${1:?usage: scripts/release-notes.sh vX.Y.Z}
ver=${tag#v}
notes=docs/releases/$tag.md
bad() { echo "$notes: $*"; exit 1; }
[ -s "$notes" ] || { echo "there are no notes for $tag: write $notes"; exit 1; }
for name in "\`blood-anything-$ver-linux-x86_64.tar.gz\`" "\`blood-anything-$ver-windows-x86_64.zip\`" "\`SHA256SUMS.txt\`" "/$tag/install.sh" "/$tag/install.ps1" "/$tag/CHANGELOG.md"; do
  grep -qF -- "$name" "$notes" || bad "does not name $name"
done
# Packages are signed since 0.3.1, and the notes say how to check that.
[ "$tag" = v0.3.0 ] || grep -qF "gh attestation verify" "$notes" || bad "does not say how to check a package: gh attestation verify FILE -R 0xCydral/blood-anything"
# A link left over from the notes it was copied from.
other=$(grep -oE 'blood-anything/(blob/|tree/)?v[0-9]+\.[0-9]+\.[0-9]+/[^)" ]*' "$notes" | grep -v "/$tag/" | sort -u || true)
[ -z "$other" ] || bad "links to another version: $other"
echo "$notes names both packages, the checksums and both installers"
