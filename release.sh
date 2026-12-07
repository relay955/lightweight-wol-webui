#!/usr/bin/env bash
set -euo pipefail

if [[ $(uname -s) != Linux ]]; then
    echo 'Run this release build on Linux.' >&2
    exit 1
fi

cd -- "$(dirname -- "${BASH_SOURCE[0]}")"
project_dir=$PWD
binary=lightweight-wol-webui
archive="$project_dir/target/$binary-linux-$(uname -m).tar.gz"
staging_dir=$(mktemp -d)
trap 'rm -rf -- "$staging_dir"' EXIT

(
    cd frontend
    pnpm install --frozen-lockfile --prod=false
    WOL_FRONTEND_OUTPUT_DIR="$staging_dir/static" pnpm build
)
test -f "$staging_dir/static/index.html"

cargo build --release --locked --bin "$binary" --target-dir "$project_dir/target"
install -m 755 "$project_dir/target/release/$binary" "$staging_dir/$binary"
install -m 644 Rocket.toml "$staging_dir/Rocket.toml"

tar -czf "$staging_dir/release.tar.gz" -C "$staging_dir" "$binary" Rocket.toml static
mv -- "$staging_dir/release.tar.gz" "$archive"
printf 'Linux release: %s\n' "$archive"
