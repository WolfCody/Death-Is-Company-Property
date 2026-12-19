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
Company draws its original trim, mural, pipes, twin lights, doors and floor scatter
through its own renderer. Dungeon's GLES materials and bodycam post-processing
are not included. This only selects the map for GuNTest / LAB.
