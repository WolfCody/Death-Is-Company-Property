# Architecture

## Rust-only rule
Gameplay, simulation, rendering, UI and platform entry points belong to Rust crates. Android uses NativeActivity through android-activity; there is no Java/Kotlin gameplay or HUD layer.

## Workspace
- wolf-engine: deterministic math, arena collision, operators, weapons and injuries.
- company-game: contracts, salvage, extraction, redeployment and corporate debt.
- company-ui: layout, touch navigation and pixel rendering for the original preflight terminal.
- company-android: minimal Android NativeActivity entry point.

## First vertical slice
One derelict station, one salvage contract, hostile squad, weapon handling, body-part injuries, extraction and death/redeployment debt.

## Porting from RUST_COOL_Dungeon
The GuNTest source is GPL-3.0-or-later. Port only isolated Rust systems after reviewing their dependencies and adapting them to this engine. Preserve provenance in source headers. Do not copy Dungeon campaign, saves, Java HUD, city or bosses. Operator and weapon models are approved by the project owner for evaluation, but each asset's actual file provenance and embedded third-party license must still be checked before redistribution.

## Rendering
The first commit establishes simulation and Android NativeActivity packaging. The next milestone is the Rust-owned 3D renderer and touch HUD; an Android APK that boots is not considered a playable 3D build until arena geometry, camera, input and combat are rendered and exercised on device.

The preflight suit check reads the contract's actual health, salvage, debt and soup price without advancing the simulation. Android redraws the software surface on input or lifecycle changes, not every frame. The terminal surface is separate from the future station renderer and does not implement a second gameplay mode.
