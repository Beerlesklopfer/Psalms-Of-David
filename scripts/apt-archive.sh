#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2026 Joerg Bernau <Joerg@bernau.family>
# SPDX-License-Identifier: AGPL-3.0-or-later
# Builds the apt archive of David and Psalms from a folder of .deb packages:
#
#   scripts/apt-archive.sh <folder with .deb files> <output folder>
#
# The output is a plain apt repository (suite "stable", component "main", amd64 and arm64) that any web server can serve;
# GitHub Pages serves it below /apt (see .github/workflows/pages.yml). With GPG_KEY_ID set (a secret key in the keyring) the
# index is signed (InRelease and Release.gpg) and the public key is put next to it as david-archive-keyring.gpg (for signed-by)
# and david-archive-keyring.asc; without it the script stops, because apt does not take an unsigned archive. A key with a passphrase
# takes it from GPG_PASSPHRASE.
set -euo pipefail
src=$(realpath "$1")
out=$2
suite=stable
component=main
arches=(amd64 arm64)

[ -n "${GPG_KEY_ID:-}" ] || { echo "apt-archive: GPG_KEY_ID is not set; apt does not take an unsigned archive" >&2; exit 1; }
shopt -s nullglob
debs=("$src"/*.deb)
[ ${#debs[@]} -gt 0 ] || { echo "apt-archive: no .deb in $src" >&2; exit 1; }

rm -rf "$out"
mkdir -p "$out/pool/$component"
for deb in "${debs[@]}"; do
    # Each package below its own letter, as Debian does it: pool/main/d/david-server/…
    name=$(dpkg-deb --field "$deb" Package)
    mkdir -p "$out/pool/$component/${name:0:1}/$name"
    cp "$deb" "$out/pool/$component/${name:0:1}/$name/"
done

cd "$out"
sign=(--batch --yes --local-user "$GPG_KEY_ID")
[ -z "${GPG_PASSPHRASE:-}" ] || sign+=(--pinentry-mode loopback --passphrase "$GPG_PASSPHRASE")
for arch in "${arches[@]}"; do
    dir="dists/$suite/$component/binary-$arch"
    mkdir -p "$dir"
    # Packages of this architecture and those for all.
    apt-ftparchive --arch "$arch" packages "pool/$component" > "$dir/Packages"
    gzip -9 --keep --no-name "$dir/Packages"
done
apt-ftparchive \
    -o "APT::FTPArchive::Release::Origin=David" \
    -o "APT::FTPArchive::Release::Label=David" \
    -o "APT::FTPArchive::Release::Suite=$suite" \
    -o "APT::FTPArchive::Release::Codename=$suite" \
    -o "APT::FTPArchive::Release::Architectures=${arches[*]}" \
    -o "APT::FTPArchive::Release::Components=$component" \
    -o "APT::FTPArchive::Release::Description=David, the family media server, and Psalms, its player" \
    release "dists/$suite" > "dists/$suite/Release"
gpg "${sign[@]}" --clearsign --output "dists/$suite/InRelease" "dists/$suite/Release"
gpg "${sign[@]}" --armor --detach-sign --output "dists/$suite/Release.gpg" "dists/$suite/Release"
gpg --batch --yes --export "$GPG_KEY_ID" > david-archive-keyring.gpg
gpg --batch --yes --armor --export "$GPG_KEY_ID" > david-archive-keyring.asc
find . -type f | sort
