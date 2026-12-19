# DEATH IS COMPANY PROPERTY

**«Банка супа стоит дороже твоей жизни».**

A Rust-first tactical scavenging FPS / space horror game powered by Wolf Engine.

> Your soul belongs to the corporation. Death is a payroll event. Lost equipment becomes debt.

## Current prototype foundation
- Standalone Rust workspace; no Dungeon campaign or legacy Java HUD.
- Wolf Engine simulation: arena grid, line-of-sight, operator state, weapon magazine/reload and body-part trauma.
- First contract loop: salvage pickup, extraction and corporate debt on redeployment.
- Android NativeActivity entry point is Rust-only through `android-activity`.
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
cargo apk build --package company-android --target aarch64-linux-android --release
```

**Milestone status:** this is the simulation foundation and Android boot shell. A visible, controllable 3D station renderer, camera, combat presentation and touch HUD are not implemented yet. The CI APK must not be mistaken for a playable FPS until those systems are built and tested on a device.

See [architecture](docs/ARCHITECTURE.md).
