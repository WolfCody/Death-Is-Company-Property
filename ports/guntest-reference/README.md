# GuNTest porting ledger

The source snapshots in this directory are preserved from WolfCody/RUST_COOL_Dungeon, branch main0, for controlled adaptation. Most are intentionally not compiled. The unmodified map builder is now compiled through the Wolf Engine GuNTest adapter; one source drives both the original geometry and the collision grid.

| Snapshot | Original role | New-engine target |
| --- | --- | --- |
| runtime_guntest.rs | isolated live-fire drill, squad behavior, weapon cadence, collision-aware AI | wolf-engine combat/AI + company-game encounter system |
| trauma.rs | seven-zone injury, bleeding, fracture, armour, treatment and mobility | wolf-engine injury system (replace the initial simplified prototype) |
| world_mesh_gun_test.rs | 27x26 arena, wall/prop geometry and collision grid | live GuNTest drill and Company software renderer |
| wf516_viewmodel.rs | WF516 “Dzek” authored procedural weapon mesh, receiver/bolt/magazine parts and model-specific geometry | wolf-engine weapon viewmodel + new renderer (adapt private mesh/pose/GPU interfaces) |

The new wolf-engine implementations are currently initial portable foundations, not a complete line-for-line port. The next porting pass must recover the advanced trauma semantics and tactical AI while removing Dungeon campaign/runtime coupling. The reference snapshots remain untouched so behavior can be compared during migration.

Source license: GPL-3.0-or-later. Original project: https://github.com/WolfCody/RUST_COOL_Dungeon


## Active map

The map file matches Dungeon `main0` at `7402c2765ee36a6e818036cf6988bef1a57642b3`
(blob `1855b1707e6686a05f1670f7bad3673068391205`). Keep the snapshot verbatim.
Company draws its original trim, mural, pipes, twin lights, doors and floor scatter
through its own renderer. Dungeon's GLES materials and bodycam post-processing
are not included. This only selects the map for GuNTest / LAB.
