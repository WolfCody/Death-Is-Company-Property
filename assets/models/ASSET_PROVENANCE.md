# Approved owner assets

Imported from WolfCody/RUST_COOL_Dungeon branch main0 with the project owner's explicit approval.

## Character
- black_Wolf_Dzek/body.bin
- black_Wolf_Dzek/arms.bin
- black_Wolf_Dzek/texture_camo.png

## Weapons / equipment
- makarov_pm/*.obj, *.mtl
- desert_eagle/*.obj, *.mtl
- f1_grenade/*.obj, *.mtl

Source: https://github.com/WolfCody/RUST_COOL_Dungeon/tree/main0/rust/crates/dungeon-render/assets/models

These are preserved as source assets, not yet loaded into the new renderer. Runtime integration must validate binary mesh format, coordinate scale, materials, rig/pose compatibility, collision bounds and Android GPU upload. Do not assume the packed character mesh binaries are interchangeable with glTF/OBJ.

The Dungeon source repository is GPL-3.0-or-later for code. Asset provenance is tracked separately here; this notice records the owner's explicit cross-project permission and is not a blanket relicensing of third-party material.

## WF516 “Dzek” owner model
- Source implementation: `ports/guntest-reference/wf516_viewmodel.rs` (copied from `WolfCody/RUST_COOL_Dungeon`, branch `main0`, `rust/crates/dungeon-render/src/viewmodel/wf516.rs`).
- The WF516 is authored as a procedural Rust mesh from the owner's side-elevation artwork; it is not an OBJ/GLB file in the source location.
- This is a preserved source snapshot for adaptation, not yet connected to the new game's renderer. The source viewmodel depends on the Dungeon renderer's private mesh types, reload rig, arm anchors and foreground GPU packet contract; those dependencies must be ported deliberately rather than copying it into the new crate unchanged.
- Owner explicitly confirmed that WF516 is a purchased model and approved its transfer into this project.
