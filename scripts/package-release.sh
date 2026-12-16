#!/usr/bin/env bash
# Build the native GitHub release archive locally. Nothing is published.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"

target_dir="${CARGO_TARGET_DIR:-target}"
host="$(rustc -vV | sed -n 's/^host: //p')"
version="$(python3 -c 'import tomllib; print(tomllib.load(open("Cargo.toml", "rb"))["workspace"]["package"]["version"])')"
archive="yoctui-v$version-$host.tar.gz"
output="$target_dir/dist/v$version/$host"

cargo fetch --locked
cargo deny --locked check licenses
./scripts/verify-third-party-notices.sh
cargo build --release --locked -p yoctui --target-dir "$target_dir"

mkdir -p "$output"
stage="$(mktemp -d "$output/stage.XXXXXXXX")"
trap 'rm -rf "$stage"' EXIT
install -s -m 755 "$target_dir/release/yoctui" "$stage/yoctui"
test "$("$stage/yoctui" --version)" = "yoctui $version"
cp LICENSE README.md "$stage/"
cp -R crates/yoctui-cli/licenses "$stage/"
cp docs/compliance/THIRD_PARTY_NOTICES.md "$stage/licenses/"
tar -czf "$stage/$archive" -C "$stage" yoctui LICENSE README.md licenses
mv "$stage/$archive" "$output/"
(cd "$output" && sha256sum "$archive" > SHA256SUMS)
printf 'Release archive and checksums in %s\n' "$output"
