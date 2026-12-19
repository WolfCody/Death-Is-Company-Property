# Playable shift roadmap

Contract 001 now reuses the 3D simulation with a separate in-memory manifest and payroll. See [the route](SHIFT_001_RU.md) and [controls](../README.md). The sequence below records the original acceptance plan. The three landing sites share per-site collision and render plans, rendered salvage props and atomic per-site payroll. The player launches directly from PLAY, starts with the PM, recovers enemy rifles and advances between locations on extraction. Station enemies have distinct profiles and sustained fire. Active shifts are in-memory; narrative consequences and persistent live-shift snapshots remain open.

## Historical baseline

The merged milestones through PR #9 provide:

- A standalone Rust workspace and Rust `NativeActivity` Android entry point.
- The corporate preflight terminal and suit-check readout.
- An isolated, in-memory GuNTest 3D lab with the original map geometry, collision, four-finger input, camera movement, leaning, reload, hitscan, hostile AI, traces, and audio.
- The original WF516 first-person viewmodel, Dzek hands, and the approved Wolf Engine operator mesh API.
- Landscape APK packaging and CI checks that reject project-owned Java, Kotlin, and Gradle application code.

The lab intentionally does not update the campaign contract. Its target silhouettes are still renderer placeholders. The 3D renderer is a CPU prototype and has not been validated on a physical Android device. These are known boundaries, not completed features.

## First playable shift: acceptance contract

A shift is considered playable only when one authoritative Rust session owns all of the following:

1. **Infiltration:** enter a station scene from the contract terminal; player position, health, weapon state, and contract state come from the same session.
2. **Navigation:** walk, look, lean, collide with station geometry, and interact without input sticking after pause, focus loss, orientation change, or window recreation.
3. **Combat:** hostiles are visible world entities with health and deterministic damage; shots use one authoritative hit result for damage, impact, and presentation. Cover must block both damage and cosmetic effects.
4. **Salvage:** at least one world pickup can be collected once, updates the contract's salvage value, and cannot be duplicated by repeated interaction.
5. **Extraction:** a station exit can be activated; extraction transitions the same contract to `Extracted` and returns a truthful result to the terminal.
6. **Failure and debt:** death transitions to `Failed`; redeployment applies lost-equipment debt exactly once and restores a valid player state.
7. **Persistence boundary:** the GuNTest lab remains a non-campaign test mode. Only the real shift writes campaign state.

## Implementation sequence

### 1. Unify simulation ownership

- Introduce a Rust session boundary in `company-game` that owns the active contract and the 3D shift state.
- Reuse existing `Operator`, `Arena`, `HostileBrain`, `Weapon`, injury, and raycast primitives where their semantics match.
- Move prototype-only map/session setup behind an adapter; do not maintain two competing player or weapon states.
- Keep rendering and Android input as consumers of immutable/read-only frame data plus explicit input commands.

**Gate:** tests prove that movement, health, ammo, hostile damage, and contract transitions all mutate the same session; the GuNTest lab still cannot mutate campaign state.

### 2. Add minimum interaction loop

- Add typed world interaction targets for salvage and extraction.
- Require range and line-of-sight checks; make collection and extraction idempotent.
- Keep salvage accounting in `company-game`, not in the renderer or HUD.
- Add tests for repeated interaction, blocked interaction, out-of-range interaction, and extraction from invalid states.

**Gate:** a host-side deterministic test completes a shift without Android or renderer dependencies.

### 3. Replace visual placeholders only when data is ready

- Render hostile entities from the existing Company-side entity state rather than inventing a second enemy list in the UI.
- Keep the owned Wolf appearance as the default player appearance. Do not automatically spawn the other six optional roster appearances.
- Do not import additional Dungeon models, campaign systems, HUD assets, or unrelated gameplay systems to make the prototype look complete.
- Keep the original WF516 first-person model and its muzzle/reload sockets authoritative.

**Gate:** rendered hostile positions and alive/dead state match the simulation; occlusion and shot feedback agree with the authoritative hit result.

### 4. Android quality gate

- Keep the Android application Rust-only through `android-activity` / `NativeActivity`.
- Keep the current four-finger touch model and clear all pointer state on cancel, pause, focus loss, and surface loss.
- Exercise landscape recreation, repeated entry/exit, rapid fire/reload, low-ammo states, and death/redeployment.
- Measure frame time and memory on a physical ARM64 device before replacing the CPU prototype with a more complex renderer.

**Gate:** CI formatting, workspace tests, strict Clippy, Rust-only source enforcement, and ARM64 APK packaging pass; a physical-device smoke test confirms the first shift is usable.

## Hard constraints

- Rust is the application and gameplay language. Java, Kotlin, Gradle application modules, and a Java/JNI gameplay bridge are prohibited.
- Keep `Death-Is-Company-Property` independent from `RUST_COOL_Dungeon`. The donor repository is read-only; never change its files or branches.
- Port only the smallest necessary Rust modules after adapting their types and dependencies to Company. Preserve source provenance and verify asset licenses.
- Do not copy the Dungeon campaign, saves, Shattered UI/HUD, city, bosses, or unrelated systems.
- Do not claim device rendering, performance, or playability from host tests or APK packaging alone.

## Immediate next engineering task

Implement step 1 as a small, reviewable Rust-only PR: define the shared shift/session API and migrate the current drill's authoritative player/combat state behind it without adding new models or changing the GuNTest lab's no-campaign-write guarantee. Add deterministic tests before connecting salvage and extraction.
