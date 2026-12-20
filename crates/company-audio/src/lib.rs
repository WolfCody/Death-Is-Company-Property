// SPDX-License-Identifier: GPL-3.0-or-later
//! GuNTest sound banks, decoded once in Rust. Kira mixes; Symphonia decodes.
use kira::sound::{static_sound::StaticSoundData, PlaybackPosition::Samples};
use std::{io::Cursor, sync::OnceLock};

const RATE: usize = 48_000;
const TAKES: usize = 4;
const HANDLING: usize = 2 * TAKES * RATE;
const HALF_SECOND: usize = RATE / 2;

const BANK: &[u8] = include_bytes!("../../../assets/audio/wf516.ogg");
const STEPS: [&[u8]; 6] = [
    include_bytes!("../../../assets/audio/step_left_1.ogg"),
    include_bytes!("../../../assets/audio/step_left_2.ogg"),
    include_bytes!("../../../assets/audio/step_left_3.ogg"),
    include_bytes!("../../../assets/audio/step_right_1.ogg"),
    include_bytes!("../../../assets/audio/step_right_2.ogg"),
    include_bytes!("../../../assets/audio/step_right_3.ogg"),
];

struct Bank {
    cabin: [StaticSoundData; 6],
    rifle: StaticSoundData,
    pm: [StaticSoundData; 4],
    steps: [StaticSoundData; 6],
}
static SOUNDS: OnceLock<Result<Bank, String>> = OnceLock::new();

fn sound(bytes: &'static [u8]) -> Result<StaticSoundData, String> {
    StaticSoundData::from_cursor(Cursor::new(bytes)).map_err(|e| e.to_string())
}
fn load() -> Result<&'static Bank, String> {
    SOUNDS
        .get_or_init(|| {
            let rifle = sound(BANK)?;
            if rifle.sample_rate != RATE as u32 || rifle.num_frames() < HANDLING + 3 * HALF_SECOND {
                return Err(String::from("WF516 bank has incorrect rate or length"));
            }
            let steps = STEPS
                .into_iter()
                .map(sound)
                .collect::<Result<Vec<_>, _>>()?;
            let steps = steps
                .try_into()
                .map_err(|_| String::from("wrong number of footsteps"))?;
            Ok(Bank {
                cabin: Cabin::ALL.map(cabin_sound),
                rifle,
                steps,
                pm: std::array::from_fn(pm_sound),
            })
        })
        .as_ref()
        .map_err(Clone::clone)
}

/// Original stylized station sound effects. Generated once and shared by
/// cheap Kira handles; no allocation or synthesis on a trigger press.
fn pm_sound(kind: usize) -> StaticSoundData {
    let mut seed = 0x1234_9876u32.wrapping_add(kind as u32);
    let mut previous = 0.;
    let len = if kind == 0 { RATE / 2 } else { RATE / 7 };
    let frames = (0..len)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            let n = seed as f32 / u32::MAX as f32 * 2. - 1.;
            let low = previous * 0.82 + n * 0.18;
            let high = n - low;
            previous = low;
            let env = |start: f32, decay: f32| {
                if t >= start {
                    (-(t - start) * decay).exp()
                } else {
                    0.
                }
            };
            let sound = if kind == 0 {
                (high * 0.76 + low * 0.94) * env(0., 105.)
                    + low * 0.40 * env(0., 15.)
                    + high * 0.12 * env(0.026, 35.)
                    + low * 0.18 * env(0.071, 22.)
                    + low * 0.13 * env(0.113, 24.)
            } else {
                let f = 580. + kind as f32 * 260.;
                (high * 0.30 + (t * f * std::f32::consts::TAU).sin() * 0.28) * env(0., 115.)
                    + high * 0.16 * env(0.043, 150.)
            };
            let v = (sound * 0.85).clamp(-0.95, 0.95);
            kira::Frame { left: v, right: v }
        })
        .collect::<Vec<_>>();
    StaticSoundData {
        sample_rate: RATE as u32,
        frames: frames.into(),
        settings: Default::default(),
        slice: None,
    }
}
/// Short structure-borne sounds inside the cockpit. The engine, winch and
/// cutter overlap on a 32-tick cadence. No external samples are needed.
#[derive(Clone, Copy)]
pub enum Cabin {
    Drive,
    Laser,
    Reel,
    Latch,
    Hull,
    Ring,
}
impl Cabin {
    const ALL: [Self; 6] = [
        Self::Drive,
        Self::Laser,
        Self::Reel,
        Self::Latch,
        Self::Hull,
        Self::Ring,
    ];
}

fn cabin_sound(cue: Cabin) -> StaticSoundData {
    let mut seed = 516_u32;
    let mut low = 0.;
    let frames = (0..RATE / 3)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let n = seed as f32 / u32::MAX as f32 * 2. - 1.;
            low += (n - low) * 0.08;
            let tone = |hz: f32| (t * std::f32::consts::TAU * hz).sin();
            let fade = (t * 65.).min(1.) * ((1. / 3. - t) * 15.).min(1.);
            let sample = match cue {
                Cabin::Drive => 0.068 * tone(75.) + 0.045 * tone(112.5) + low * 0.18,
                Cabin::Laser => {
                    (0.09 * tone(375.) + 0.056 * tone(750.) + 0.03 * n) * (0.8 + 0.2 * tone(30.))
                }
                Cabin::Reel => {
                    0.07 * tone(112.5) + (-50. * (t % 0.06667)).exp() * (low * 0.58 + n * 0.1)
                }
                Cabin::Latch => {
                    0.14 * (tone(660.) + 0.7 * tone(990.)) * (-10. * t).exp()
                        + low * 0.6 * (-35. * t).exp()
                }
                Cabin::Ring => {
                    // A pair of uneven bells, recorded through the little service mic.
                    let hammer = (-26. * (t % 0.078)).exp();
                    (0.095 * tone(842.) + 0.065 * tone(1141.) + 0.03 * tone(2074.)) * (0.4 + hammer)
                        + 0.065 * hammer * n
                }
                Cabin::Hull => {
                    (0.42 * tone(145. - 175. * t) + 0.7 * low + 0.1 * n) * (-15. * t).exp()
                }
            };
            let v = sample * fade;
            kira::Frame { left: v, right: v }
        })
        .collect::<Vec<_>>();
    StaticSoundData {
        sample_rate: RATE as u32,
        frames: frames.into(),
        settings: Default::default(),
        slice: None,
    }
}

/// Cheap handles referencing shared decoded buffers; no file or decode during a shot.
pub struct DrillBank {
    bank: &'static Bank,
    random: u32,
    previous: usize,
    step: usize,
}
impl DrillBank {
    pub fn new() -> Result<Self, String> {
        Ok(Self {
            bank: load()?,
            random: 0x516d_2e1a,
            previous: 3,
            step: 0,
        })
    }
    pub fn cabin(&self, cue: Cabin) -> StaticSoundData {
        self.bank.cabin[cue as usize].clone()
    }
    pub fn pm_fire(&self) -> StaticSoundData {
        self.bank.pm[0].clone()
    }
    pub fn pm_reload(&self, i: usize) -> Option<StaticSoundData> {
        self.bank.pm.get(i + 1).cloned()
    }
    pub fn fire(&mut self, indoors: bool) -> StaticSoundData {
        // The donor's deterministic no-repeat take selection.
        self.random ^= self.random << 13;
        self.random ^= self.random >> 17;
        self.random ^= self.random << 5;
        self.previous = (self.previous + 1 + self.random as usize % (TAKES - 1)) % TAKES;
        let start = (self.previous + usize::from(indoors) * TAKES) * RATE;
        self.bank
            .rifle
            .slice(Samples(start)..Samples(start + RATE))
            .volume(-0.65)
    }
    /// Arena-only spatial NPC cue. Uses the already attributed Company bank,
    /// which keeps the donor's distance/pan/voice behavior without importing
    /// an uncredited legacy WAV from the previous game.
    pub fn hostile(&mut self, distance: f32, pan: f32, voice: u8) -> StaticSoundData {
        let gain = 0.58 / (1. + 0.082 * distance.max(0.));
        self.fire(true)
            .volume(20. * gain.log10())
            .panning(kira::Panning(pan.clamp(-1., 1.) * 0.68))
            .playback_rate(0.79 + 0.045 * f64::from(voice.min(3)))
    }
    pub fn reload(&self, index: usize) -> Option<StaticSoundData> {
        if index >= 3 {
            return None;
        }
        let start = HANDLING + index * HALF_SECOND;
        Some(
            self.bank
                .rifle
                .slice(Samples(start)..Samples(start + HALF_SECOND))
                .volume(-2.5),
        )
    }
    pub fn footstep(&mut self) -> StaticSoundData {
        let index = (self.step / 2 + self.step % 2 * 3) % 6;
        self.step = (self.step + 1) % 6;
        self.bank.steps[index].clone().volume(-10.0)
    }
}

#[cfg(target_os = "android")]
pub mod android {
    use super::*;
    use kira::{
        effect::compressor::CompressorBuilder, track::MainTrackBuilder, AudioManager,
        AudioManagerSettings, DefaultBackend,
    };
    use std::time::Duration;

    pub struct Mixer {
        manager: AudioManager<DefaultBackend>,
        bank: DrillBank,
    }
    impl Mixer {
        pub fn new() -> Result<Self, String> {
            let bank = DrillBank::new()?;
            let settings = AudioManagerSettings {
                main_track_builder: MainTrackBuilder::new().with_effect(
                    CompressorBuilder::new()
                        .threshold(-4.0)
                        .ratio(4.0)
                        .attack_duration(Duration::from_millis(2))
                        .release_duration(Duration::from_millis(85))
                        .makeup_gain(0.0)
                        .mix(1.0),
                ),
                ..AudioManagerSettings::default()
            };
            let manager =
                AudioManager::<DefaultBackend>::new(settings).map_err(|e| e.to_string())?;
            Ok(Self { manager, bank })
        }
        pub fn cabin(&mut self, cue: Cabin) {
            let _ = self.manager.play(self.bank.cabin(cue));
        }
        pub fn emit_hostile(&mut self, distance: f32, pan: f32, voice: u8) {
            let _ = self.manager.play(self.bank.hostile(distance, pan, voice));
        }
        pub fn emit(&mut self, shot: bool, reload: u8, steps: u8, pm: bool) {
            if shot {
                let _ = self.manager.play(if pm {
                    self.bank.pm_fire()
                } else {
                    self.bank.fire(true)
                });
            }
            for i in 0..3 {
                if reload & (1 << i) != 0 {
                    if let Some(clip) = if pm {
                        self.bank.pm_reload(i)
                    } else {
                        self.bank.reload(i)
                    } {
                        let _ = self.manager.play(clip);
                    }
                }
            }
            for _ in 0..steps.min(2) {
                let _ = self.manager.play(self.bank.footstep());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cabin_grains_have_headroom_and_fade() {
        let bank = DrillBank::new().unwrap();
        for cue in Cabin::ALL {
            let clip = bank.cabin(cue);
            assert!(clip.frames.iter().any(|v| v.left.abs() > 0.04));
            assert!(clip.frames.iter().all(|v| v.left.abs() < 0.9));
            assert!(clip.frames.last().unwrap().left.abs() < 0.001);
        }
    }
    #[test]
    fn pm_bank_is_finite_and_distinct() {
        let bank = DrillBank::new().unwrap();
        let p = bank.pm_fire();
        assert_eq!(p.num_frames(), RATE / 2);
        assert!(p
            .frames
            .iter()
            .all(|s| s.left.is_finite() && s.left.abs() <= 1.));
        assert!(bank.pm_reload(0).is_some());
    }
    #[test]
    fn original_report_and_cues_decode_and_share_the_original_pcm() {
        let mut a = DrillBank::new().unwrap();
        let mut last = 0;
        for _ in 0..20 {
            let cue = a.fire(true);
            let (s, e) = cue.slice.unwrap();
            assert!(s >= 4 * RATE && e <= 8 * RATE && e - s == RATE);
            assert_ne!(last, s);
            last = s;
            assert!(cue.frames[s..s + 480].iter().any(|f| f.left.abs() > 0.10));
            assert!(cue.frames[s..e]
                .iter()
                .all(|f| f.left.abs() < 1.0 && f.right.abs() < 1.0));
        }
        for i in 0..3 {
            assert_eq!(a.reload(i).unwrap().num_frames(), HALF_SECOND);
        }
        assert!(a.reload(3).is_none());
    }
    #[test]
    fn footsteps_alternate_over_all_six_original_takes() {
        let mut a = DrillBank::new().unwrap();
        let first = a.footstep();
        let mut takes = vec![first.clone()];
        for _ in 0..5 {
            let take = a.footstep();
            assert!(take.num_frames() > 0);
            assert!(!takes
                .iter()
                .any(|prev| std::sync::Arc::ptr_eq(&prev.frames, &take.frames)));
            takes.push(take);
        }
        assert!(std::sync::Arc::ptr_eq(&first.frames, &a.footstep().frames));
    }
}
