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

## GuNTest mobile prototype

The test has its own in-memory session and uses the original 27×26 Dungeon GuNTest wall layout and four spawn positions from 67b76d483e4ad699a2cfa793d67c8b5344999dcd. The lightweight Rust renderer draws perspective geometry, clips at the near plane, and depth-tests walls and simple target silhouettes. The drill reuses the Company's existing basic opponent AI, not the full Dungeon squad tactics, materials, or player model.

The HUD uses a Company-styled four-finger layout: left thumb moves, right thumb looks, separate index-finger controls hold a lean or shoot. Lean sweeps the camera against cover and returns to centre on release. Reload and exit are release-confirmed. Input is cleared on focus or surface loss, and portrait pauses the test. No Shattered interface assets are used.

GuNTest renders the original WF516 with the field Wolf cuffs and grip anchors. Dzek camouflage remains a separate mesh variant. The DZEK button opens a separate, paused orbit inspector of the original full rest-pose body; it does not replace or recolor arena opponents. No animated third-person rig is claimed for this rest-pose asset.

Shot presentation reads an ephemeral hit-result packet emitted only when the prototype's existing hitscan accepts a shot. The amber tracer clips to walls and floors and is depth-tested against the scene. Terminal/inspector modes remain silent and release the Android audio stream. Original GuNTest-compatible WF516 and footstep audio is [documented separately](../assets/audio/PROVENANCE.md).

The Company GuNTest operator accelerates and brakes in world space, clears velocity into blocked axes and drives its body sway only from actual movement. Drag deltas are divided over pending simulation ticks. The view and held rifle interpolate together using the shortest angular path. Hits use the fixed-step sight ray before recoil, and the flash and tracer start at the visible muzzle after recoil. A shot bypasses interpolation for its initial impulse. Pausing or losing focus clears held momentum without changing the contract or reload progression.

The Company Dzek inspection variant omits only the verified, disconnected cape triangle group in the original packed body. Source `body.bin`, first-person `arms.bin` and `texture_camo.png` are unchanged and match the corresponding Dungeon blobs. The inspector is still a rest-pose inspection, not an animated third-person character.
