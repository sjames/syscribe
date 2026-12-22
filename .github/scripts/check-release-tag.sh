#!/usr/bin/env bash
# GH #629 (ADR-SYS-CAPS-001, REQ-TRS-MINVER-003): a release tag must be exactly "v" + the crate version, and a
# released version never carries a pre-release identifier (main is X.Y.0-dev between releases; the release commit
# drops "-dev").
#
# Usage: check-release-tag.sh <tag> [<Cargo.toml>]   (default: crates/syscribe/Cargo.toml)
set -euo pipefail
tag="${1:?usage: check-release-tag.sh <tag> [<Cargo.toml>]}"
manifest="${2:-crates/syscribe/Cargo.toml}"
version=$(awk '/^\[package\]/{p=1; next} /^\[/{p=0} p && /^version *=/{gsub(/[" ]/, ""); sub(/^version=/, ""); print; exit}' "$manifest")
if [ -z "$version" ]; then
    echo "error: no [package] version in $manifest" >&2
    exit 1
fi
case "$version" in
    *-*) echo "error: crate version $version carries a pre-release identifier; the release commit sets the exact release version" >&2; exit 1 ;;
esac
if [ "$tag" != "v$version" ]; then
    echo "error: tag $tag does not match the crate version $version (expected v$version)" >&2
    exit 1
fi
echo "tag $tag matches crate version $version"
