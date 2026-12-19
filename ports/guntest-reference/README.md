# GuNTest porting ledger

The source snapshots in this directory are preserved from WolfCody/RUST_COOL_Dungeon, branch main0, for controlled adaptation. Most are intentionally not compiled. The unmodified map builder is now compiled through the Wolf Engine GuNTest adapter; one source drives both the original geometry and the collision grid.

| Snapshot | Original role | New-engine target |
| --- | --- | --- |
| runtime_guntest.rs | isolated live-fire drill, squad behavior, weapon cadence, collision-aware AI | live AI/cover/search/radio/plates in `company-game/drill_squad.rs` |
| trauma.rs | seven-zone injury, bleeding, fracture, armour, treatment and mobility | exact active `wolf-engine/src/trauma.rs` plus Company MED HUD |
| world_mesh_gun_test.rs | 27x26 arena, wall/prop geometry and collision grid | live GuNTest drill and Company software renderer |
| wf516_viewmodel.rs | WF516 “Dzek” authored procedural weapon mesh, receiver/bolt/magazine parts and model-specific geometry | live Wolf Engine WF516 foreground |

The baseline reference snapshots remain untouched. The new gameplay donor is
[Dungeon workflow 50536582054](https://github.com/WolfCody/RUST_COOL_Dungeon/actions/runs/50536582054),
commit `7402c2765ee36a6e818036cf6988bef1a57642b3`.

- The trauma module is byte-identical to that commit. The HUD reads its native
  condition directly, without the Java/JNI packet hop. The original navigation,
  squad logic and weapon-state machine use a flat-grid Company adapter.
- Company keeps its own landscape HUD, renderer, first-person inertia, audio
  backend and fixed step. It replaces the Company drill only; the standalone
  salvage contract, the Dungeon campaign, and private LABs are not imported.
- Company sprint starts at the outer forward stick. Jump is separate. Care
  occupies the hands until completion or cancellation. Readouts include injuries,
  armour, blood, pain, shock, breath, pulse and the sector outcome.
- In the donor the player viewmodel is already WF516 despite the historical
  internal Ak102 weapon slot identifier. NPC art is handled separately.

Source license: GPL-3.0-or-later. Original project: https://github.com/WolfCody/RUST_COOL_Dungeon


## Active map

The map file matches Dungeon `main0` at `7402c2765ee36a6e818036cf6988bef1a57642b3`
(blob `1855b1707e6686a05f1670f7bad3673068391205`). Keep the snapshot verbatim.
Company draws its original trim, mural, pipes, twin lights, doors and floor scatter.
The GuNTest GLSL lighting/material logic and bodycam pass from the donor
`FpsGpuRenderer.java` are translated into native Rust in `guntest_light.rs`.
The 72° vertical FOV, original ADS lens height and approach/exit rates, and
GuNTest damage vignette use the donor settings. The HUD layout follows the
original test scene using Company's own typeface, wording and artwork.
The PHOTO button writes a 1280×576 clean PNG to Pictures/Company on Android 29+
when MediaStore is available. The device smoke workflow builds the same
NativeActivity for x86_64, in addition to the normal ARM64 APK job.

On compatible Android surfaces, GuNTest now draws static geometry, moving
fighters and world tracers on GLES 3 with a 1280×576 offscreen target. The
bodycam pass and compositing run on the GPU; the WF516 uses the world target at full resolution with cleared depth.
Only the touch HUD is composited afterward. The original 120 Hz simulation cadence
is independent of the per-user 30/60/120 FPS display limit. Android receives
a Surface refresh-rate hint while the drill is active. The CPU path is the
fallback, and it still produces clean stills. Nothing here guarantees 120
FPS on specific hardware.

Input follows the donor physical-pixel drag convention (0.004 rad/px at 100%,
range 50–150%); shouldering the WF516 scales look continuously to 72% at
full aim. Device-local settings in the separate Dungeon app are not read.
This only modifies GuNTest / LAB.

## Rechecking the WF516 transfer

With Dungeon checked out at `7402c2765ee36a6e818036cf6988bef1a57642b3`,
run `bash tools/check_wf516.sh /path/to/RUST_COOL_Dungeon` from Company.
The tool builds a temporary Rust comparison crate. The APK has no dependency
on Dungeon. It checks both arm variants at 101 reload samples with cycling
bolt values, including the model-space positions, UVs, RGB, muzzle socket
and GPU part offsets. A second sweep compares grip, lens and muzzle
transforms during shouldering, lean, bob, inertial lag and kick.

The GLES pass uploads 3,914 triangles once per context. Only the transform,
part offsets and lighting uniforms change during play. The clear area of
the lens discards fragments. The red ring and dot follow the camera ray.
The software fallback uses the same lens and pose with approximate lighting.
For device testing use **GuNTest → AIM**, pan while leaning, fire and
reload. Check the GPU/CPU indicator and FPS after focus loss and re-entry.
