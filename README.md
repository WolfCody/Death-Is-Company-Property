# DEATH IS COMPANY PROPERTY

**«Банка супа стоит дороже твоей жизни».**

A Rust-first tactical scavenging FPS / space horror game powered by Wolf Engine.

> Your soul belongs to the corporation. Death is a payroll event. Lost equipment becomes debt.

[Замысел игры и мир «Полставки»](docs/CONCEPT_RU.md) · [План первой смены](docs/SHIFT_001_RU.md)

**OPEN CONTRACT → РАДИО / INCOMING CALL** opens a replayable text prologue in Russian or English. The call is optional and does not change campaign state.

## Current prototype foundation
- Standalone Rust workspace; no Dungeon campaign or legacy Java HUD.
- Wolf Engine simulation: arena grid, line-of-sight, operator state, weapon magazine/reload and body-part trauma.
- First contract loop: salvage pickup, extraction and corporate debt on redeployment.
- Original Rust corporate terminal: contract briefing and a suit check on Android.
- GitHub Actions checks formatting, tests and Clippy, and attempts an ARM64 APK build.

## Host build
```sh
cargo fmt --all -- --check
cargo test --workspace --all-targets
cargo run -p company-game
```

## Android ARM64 APK
```sh
rustup target add aarch64-linux-android
cargo install cargo-apk
cargo apk build --package company-android --target aarch64-linux-android
```

**Milestone status:** the salvage contract still has no playable 3D shift. Android now offers a separate 3D GuNTest prototype: **Open Contract → Suit Check → GuNTest / LAB**, then turn the phone sideways. The test does not write campaign state. Exit and re-enter for a fresh session.

Preview the actual Rust UI on a host with `cargo run -q -p company-ui --example preview > company-terminal.ppm`.

See [architecture](docs/ARCHITECTURE.md).
