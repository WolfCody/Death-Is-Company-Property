#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Usage: bash tools/check_wf516.sh /path/to/RUST_COOL_Dungeon
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
donor="$(cd "${1:?Supply the RUST_COOL_Dungeon checkout}" && pwd)/rust/crates"
cmp "$root/ports/guntest-reference/wf516_viewmodel.rs" "$donor/dungeon-render/src/viewmodel/wf516.rs"
for asset in arms.bin texture_camo.png; do
    cmp "$root/assets/models/black_Wolf_Dzek/$asset" "$donor/dungeon-render/assets/models/black_Wolf_Dzek/$asset"
done
cmp "$root/assets/audio/wf516.ogg" "$donor/dungeon-audio-android/assets/wf516.ogg"

# The donor is only ever a development dependency of this disposable crate.
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
mkdir "$tmp/src"
cp "$root/tools/wf516_parity.rs" "$tmp/src/main.rs"
cat > "$tmp/Cargo.toml" <<TOML
[workspace]
[package]
name = "wf516-parity"
version = "0.0.0"
edition = "2021"
[dependencies]
wolf-engine = { path = "$root/crates/wolf-engine" }
dungeon-render = { path = "$donor/dungeon-render" }
TOML
cargo run --quiet --manifest-path "$tmp/Cargo.toml"
