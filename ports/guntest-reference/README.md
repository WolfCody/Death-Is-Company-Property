# GuNTest porting ledger

The source snapshots in this directory are preserved from WolfCody/RUST_COOL_Dungeon, branch main0, for controlled adaptation. They are intentionally outside the Cargo workspace and are not compiled.

| Snapshot | Original role | New-engine target |
| --- | --- | --- |
| runtime_guntest.rs | isolated live-fire drill, squad behavior, weapon cadence, collision-aware AI | wolf-engine combat/AI + company-game encounter system |
| trauma.rs | seven-zone injury, bleeding, fracture, armour, treatment and mobility | wolf-engine injury system (replace the initial simplified prototype) |
| world_mesh_gun_test.rs | 27x26 arena geometry, walls, collision-grid layout and environment mesh | wolf-engine station scene + renderer |
| wf516_viewmodel.rs | WF516 “Dzek” authored procedural weapon mesh, receiver/bolt/magazine parts and model-specific geometry | wolf-engine weapon viewmodel + new renderer (adapt private mesh/pose/GPU interfaces) |

The new wolf-engine implementations are currently initial portable foundations, not a complete line-for-line port. The next porting pass must recover the advanced trauma semantics and tactical AI while removing Dungeon campaign/runtime coupling. The reference snapshots remain untouched so behavior can be compared during migration.

Source license: GPL-3.0-or-later. Original project: https://github.com/WolfCody/RUST_COOL_Dungeon
