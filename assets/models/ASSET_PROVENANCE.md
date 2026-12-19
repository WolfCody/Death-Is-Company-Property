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

## Night Watch operator roster — seven owner models
- Source: `crates/wolf-engine/src/operator_models.rs`, ported from `WolfCody/RUST_COOL_Dungeon` branch `main0`, `rust/crates/dungeon-render/src/operator.rs`.
- The seven full-body operator meshes are generated procedurally by `operator_models::body(Species)`: Bear / Бур, Fox / Искра, Lynx / Шорох, Owl / Полярка, Panther / Срез, Arctic / Иней, Wolf / Волк.
- The generator preserves each operator's distinct fur, trim, uniform, eye and armor palette, head/ears, gear, tail and low-poly silhouette. This is a real mesh generator port, not seven placeholder labels or a screenshot texture.
- The module is exposed by `wolf-engine`; runtime scene spawning, animation/rig integration and Android rendering still need to be connected and verified. No claim is made that the operators are already visible in the APK.
- Owner confirmed these operator models are paid assets and explicitly requested their transfer to this project.

## WF516 “Dzek”
The original Rust geometry and visual reload curves are compiled in
`wolf_engine::wf516`. They come from RUST_COOL_Dungeon at
`67b76d483e4ad699a2cfa793d67c8b5344999dcd`:
`rust/crates/dungeon-render/src/viewmodel/wf516.rs`, with the minimal
mesh and animation helpers from `viewmodel.rs` and the first-person
Black Wolf Dzek grip fit from `viewmodel/black_wolf_dzek.rs`.
These source files are GPL-3.0-or-later. The reference snapshot under
`ports/guntest-reference` and the existing Dzek arm mesh and atlas
are unchanged. This is the original procedural in-game model, not a
mesh regenerated from a screenshot or the separately stored old AK OBJ.

The module exposes a cached model-space mesh and allocation-free pose
writing into renderer-owned memory. It retains the original geometry,
colors, UV selectors, hand anchors, magazine pivot, optic alignment
height and muzzle socket. GuNTest uses the field Wolf variant from
Dungeon `7402c2765`, including the fitted cuffs and coat colors. The
camouflage atlas remains available to the Dzek variant. The GLES 3 pass
draws the metal and optic materials in `guntest_gpu/rifle.frag`. Clean
stills and the CPU fallback use `company-ui/src/viewmodel.rs`.

## First playable contract asset scope

The first playable shift selects only:
- Player appearance: `operator_models::DEFAULT_PLAYER_MODEL` (Wolf).
- First-person weapon: WF516 “Dzek”, including its matching Black Wolf arms and atlas.

The other six paid operator appearances remain available as optional meshes but are not spawned or loaded automatically. Makarov PM is now the first contract sidearm, loaded from the owner-approved OBJ and MTL. Desert Eagle and F1 remain preserved source assets outside the first contract loadout. Do not port or bundle additional Dungeon models into the active runtime until a concrete gameplay need exists.

All model implementations used by the new project must target Wolf Engine types and renderer contracts; old Dungeon renderer buffers, campaign systems and UI bridges are not runtime dependencies.

## GuNTest arena fighters

Company's four GuNTest fighters come from the procedural **GunRig**
in `core/src/main/java/com/shatteredpixel/shatteredpixeldungeon/scenes/FpsGpuRenderer.java`
at Dungeon commit `7402c2765ee36a6e818036cf6988bef1a57642b3` (workflow
`50536582054`, GPL-3.0-or-later). Their complete solid mesh is ported to
`crates/company-ui/src/guntest_rig.rs`: four original uniform palettes,
beveled armor and cloth, helmets, visors, packs, identifying marks, and
the original 3D rifle carried by this rig. The pose consumes the original
position, facing, lean, stride, reload, flash, armor and knockdown state.
No Java, Shattered sprites, placeholder meshes or new art are needed.
Textures and the separately archived AK-102 OBJ were not used by Dungeon's
original GunRig. Company's own perspective rasterizer supplies depth and
approximate lighting rather than byte-identical donor GLES shader output.

### Graphite AK-102 attachment

The explicit GuNTest visual attachment uses the preserved
`rust/crates/dungeon-render/assets/models/ak102/ak102_v2.obj` and
`ak102_v2.mtl` from Dungeon `7402c2765`, introduced in
`3afbd8e8fbd5425d9bb7019cb491ec99896de3a4`. The donor's source ZIP
contains these files and an image preview only, with no separate terms
or attribution. No preview or archive is bundled here. This is the
1,704-triangle graphite asset, **not** WF516 (which the donor's live
first-person AK slot serves). Company caches the indexed mesh, keeps
original diffuse materials and fits it to the original GuNTest enemy
grip and flash sockets. The original procedural GunRig rifle remains
the fallback. This is a cosmetic 3D attachment only: gameplay, audio,
player equipment and simulation remain unaffected.
