# GuNTest audio provenance

Source version: [WolfCody/RUST_COOL_Dungeon at 67b76d4](https://github.com/WolfCody/RUST_COOL_Dungeon/tree/67b76d483e4ad699a2cfa793d67c8b5344999dcd).
See [the original credit list](https://github.com/WolfCody/RUST_COOL_Dungeon/blob/67b76d483e4ad699a2cfa793d67c8b5344999dcd/docs/FPS_AUDIO_ASSETS.md).

- `wf516.ogg`: the exact original 48 kHz stereo Vorbis **game mix** for the WF516. The original document credits the CC0 Prepared SFX Library, Felix Blume, ricexzeeb, and serøutōnin--deprivəd. No source recordings were extracted, regenerated, or transcoded for this port.
- `step_left_1.ogg` through `step_right_3.ogg`: exact Vorbis bytes of Fantozzi's CC0 stone footsteps from the donor's `fantozzi_stone{l,r}{1,2,3}.ogg.b64` files. Base64 is removed, with no re-encoding. Original [Fantozzi set](https://opengameart.org/content/fantozzis-footsteps-grasssand-stone); [asset kit and license](https://github.com/petroulacl/fps-asset-kit).

The bank has four dry takes, four indoor takes, three handling slices and 50 ms padding. This indoor arena uses the indoor takes. Kira decodes through Symphonia once, selects non-repeating fire takes, and uses Android's AAudio backend through CPAL. Magazine release, insert and bolt cues come from actual reload events, not UI taps; steps come from movement after collisions. The native mixer also plays enemy reports using the existing attributed indoor takes, with donor-inspired distance, panning and voice variation. The legacy `atk_ak102.wav` is not repackaged because its source credit was not established. No soundtrack, new weapon bank or old Java/JNI playback code is included.
