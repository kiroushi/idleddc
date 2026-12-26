#!/usr/bin/env bash
# Build the release assets as an unprivileged user on Arch Linux.
set -euo pipefail
cd "$(dirname "$0")/../.."
version=$(sed -n 's/^version = "\([^"]*\)"/\1/p' Cargo.toml)
[[ $version =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || exit 1
if [[ -n ${1:-} && $1 != "v$version" ]]; then
    echo "Expected tag v$version, got $1" >&2
    exit 1
fi
git diff --quiet HEAD -- || { echo "Commit changes before packaging" >&2; exit 1; }

mkdir -p target
work=$(mktemp -d "$PWD/target/arch.XXXXXXXX")
trap 'rm -rf -- "$work"' EXIT
source="idleddc-$version.tar.gz"
git archive --prefix="idleddc-$version/" HEAD | gzip -n > "$work/$source"
sha=$(sha256sum "$work/$source" | cut -d' ' -f1)
sed -e "s/@VERSION@/$version/g" -e "s/@SHA256@/$sha/g" \
    packaging/aur/PKGBUILD.in > "$work/PKGBUILD"
out="$PWD/target/release-assets"
cd "$work"
makepkg --printsrcinfo > .SRCINFO
makepkg --clean --noconfirm
pkg=(cosmic-ext-idleddc-"$version"-*-x86_64.pkg.tar.zst)
tar -czf aur.tar.gz PKGBUILD .SRCINFO
mkdir -p "$out"
# Do not mix assets from different release builds.
rm -f -- "$out"/{idleddc-*.tar.gz,cosmic-ext-idleddc-*.pkg.tar.zst,aur.tar.gz,SHA256SUMS}
cp "$source" aur.tar.gz "${pkg[@]}" "$out/"
cd "$out"
sha256sum ./*.tar.gz ./*.pkg.tar.zst > SHA256SUMS
