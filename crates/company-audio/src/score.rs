// SPDX-License-Identifier: GPL-3.0-or-later
//! "No off shift" — original score for PT-6. One persistent Kira stream,
//! fixed voice budget and a stereo feedback line. No locks in the callback.
use kira::{
    info::Info,
    sound::{Sound, SoundData},
    Frame,
};
use std::{
    f32::consts::TAU,
    sync::{
        atomic::{AtomicU8, Ordering},
        Arc,
    },
};

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Cue {
    #[default]
    Off,
    Terminal,
    Dock,
    Orbit,
    Salvage,
    Vein,
    Furnace,
    Contact,
}
impl Cue {
    const LIST: [Cue; 8] = [
        Self::Off,
        Self::Terminal,
        Self::Dock,
        Self::Orbit,
        Self::Salvage,
        Self::Vein,
        Self::Furnace,
        Self::Contact,
    ];
    fn chart(self) -> (f32, i32, [i32; 8], [i32; 8], u16) {
        // BPM, tonic, eight bars of roots, motif intervals, bass gates.
        match self {
            Self::Off => (60., 0, [0; 8], [0; 8], 0),
            Self::Terminal => (
                78.,
                38,
                [0, -4, 3, -2, 0, -4, -5, -2],
                [12, 19, 15, 14, 10, 7, 14, 12],
                0x0141,
            ),
            Self::Dock => (
                88.,
                33,
                [0, 3, -2, 5, -4, -2, 0, 7],
                [19, 12, 10, 7, 15, 14, 7, 10],
                0x1121,
            ),
            Self::Orbit => (
                104.,
                40,
                [0, 0, -4, -2, 3, 3, 5, -2],
                [7, 12, 14, 19, 22, 19, 15, 14],
                0x4949,
            ),
            Self::Salvage => (
                68.,
                35,
                [0, 0, 1, 1, -5, -5, 0, -2],
                [19, 13, 12, 7, 6, 7, 12, 3],
                0x0401,
            ),
            Self::Vein => (
                83.,
                37,
                [0, -2, -4, -5, 0, 3, -4, -2],
                [24, 19, 14, 15, 10, 14, 12, 7],
                0x1119,
            ),
            Self::Furnace => (
                96.,
                34,
                [0, 1, 0, -5, 0, -2, 1, 1],
                [12, 6, 7, 3, 12, 10, 6, 7],
                0x2493,
            ),
            Self::Contact => (
                126.,
                38,
                [0, 0, -2, 1, 0, 0, -5, -2],
                [7, 12, 7, 3, 6, 7, 10, 7],
                0x555b,
            ),
        }
    }
}
#[derive(Default, Clone, Copy)]
struct Voice {
    phase: f32,
    hz: f32,
    amp: f32,
    env: f32,
    rise: f32,
    decay: f32,
    pan: f32,
    tone: f32,
}
impl Voice {
    fn note(&mut self, n: i32, volume: f32, pan: f32, attack: f32, tail: f32, tone: f32) {
        *self = Self {
            phase: 0.,
            hz: 440. * ((n - 69) as f32 / 12.).exp2(),
            amp: volume,
            env: 0.,
            rise: attack.recip(),
            decay: tail.recip(),
            pan,
            tone,
        };
    }
    fn add(&mut self, dt: f32, frame: &mut Frame) {
        if self.amp < 0.00002 {
            return;
        }
        self.phase = (self.phase + self.hz * dt).fract();
        self.env += (self.amp - self.env) * (self.rise * dt).min(1.);
        self.amp *= 1. - self.decay * dt;
        let p = self.phase * TAU;
        let wave = (p + self.tone * (p * 2.).sin()).sin() * self.env;
        frame.left += wave * (1. - self.pan);
        frame.right += wave * (1. + self.pan);
    }
}
pub struct Score {
    cue: Cue,
    voices: [Voice; 16],
    tick: usize,
    next: f64,
    gate: f32,
    kick: f32,
    hat: f32,
    random: u32,
    prev: f32,
    echo: Vec<Frame>,
    cursor: usize,
    filter: Frame,
    remote: Arc<AtomicU8>,
}
impl Default for Score {
    fn default() -> Self {
        Self {
            cue: Cue::Off,
            voices: Default::default(),
            tick: 0,
            next: 0.,
            gate: 0.,
            kick: 0.,
            hat: 0.,
            random: 1919,
            prev: 0.,
            echo: vec![Frame::ZERO; 65536],
            cursor: 0,
            filter: Frame::ZERO,
            remote: Arc::default(),
        }
    }
}
impl Score {
    fn clock(&mut self) {
        let (bpm, key, roots, notes, gates) = self.cue.chart();
        self.next += 15. / f64::from(bpm);
        let bar = self.tick / 16;
        let beat = self.tick % 16;
        let root = key + roots[bar % 8];
        let bright = matches!(self.cue, Cue::Terminal | Cue::Orbit | Cue::Vein | Cue::Dock);
        let drive = matches!(self.cue, Cue::Orbit | Cue::Furnace | Cue::Contact);
        if beat == 0 {
            let base = bar % 2 * 4;
            let third = if matches!(root - key, -4 | 3 | -2) {
                4
            } else {
                3
            };
            for (i, (interval, pan)) in [(12, -0.35), (19, 0.39), (12 + third, 0.18), (26, -0.46)]
                .into_iter()
                .enumerate()
            {
                let v = &mut self.voices[base + i];
                v.note(
                    root + interval,
                    if i == 3 { 0.017 } else { 0.033 },
                    pan,
                    0.46,
                    2.12,
                    0.12,
                );
                v.hz *= 1. + pan * 0.005;
            }
        }
        if gates & (1 << beat) != 0 {
            self.voices[8 + (self.tick / 2) % 2].note(
                root,
                0.066,
                0.,
                0.011,
                if drive { 0.15 } else { 0.32 },
                0.35,
            );
        }
        let pattern = if self.cue == Cue::Contact {
            0x1111
        } else if bar % 4 == 3 {
            0x1081
        } else if bright {
            0x2449
        } else {
            0x0409
        };
        if pattern & (1 << beat) != 0 {
            let index = (beat / 2 + bar * 3 + (bar / 8) * 2) % 8;
            let n = key + 12 + notes[index] + if bar >= 8 && beat == 0 { 12 } else { 0 };
            let pan = if index.is_multiple_of(2) { -0.48 } else { 0.48 };
            self.voices[10 + beat / 5].note(
                n,
                0.042,
                pan,
                0.007,
                if drive { 0.24 } else { 0.54 },
                0.21,
            );
            self.voices[14].note(n + 12, 0.012, -pan, 0.003, 0.12, 0.64);
            if self.cue == Cue::Vein {
                self.voices[14].hz *= 1.014;
            }
        }
        if drive || !bar.is_multiple_of(4) {
            if beat == 0 || (drive && (beat == 10 || beat == 6)) || (beat == 8 && !bright) {
                self.kick = if drive { 1. } else { 0.55 };
            }
            if beat == 12 || beat == 4 {
                self.voices[15].note(root + 12, 0.038, 0.24, 0.001, 0.075, 0.67);
                self.hat = 0.029;
            } else if beat % 4 == 2 && (drive || bright) {
                self.hat = 0.011;
            }
        }
        self.tick = (self.tick + 1) % 256;
    }
    /// The offline audition and Android stream share sample-accurate timing.
    pub fn render(&mut self, cue: Cue, out: &mut [Frame], dt: f64) {
        if self.cue != cue {
            for v in &mut self.voices {
                v.decay = v.decay.max(4.5);
            }
            self.cue = cue;
            self.tick = 0;
            self.next = 0.;
        }
        let gain = match cue {
            Cue::Off => 0.,
            Cue::Contact => 0.30,
            Cue::Vein | Cue::Furnace | Cue::Salvage => 0.52,
            _ => 0.84,
        };
        let dt32 = dt as f32;
        let delay = (0.347 / dt).round().clamp(1., 65535.) as usize;
        for f in out {
            *f = Frame::ZERO;
            if cue == Cue::Off && self.gate < 0.0001 {
                continue;
            }
            self.gate += (gain - self.gate) * dt32 * if cue == Cue::Off { 18. } else { 5. };
            if self.next <= 0. && cue != Cue::Off {
                self.clock();
            }
            self.next -= dt;
            for v in &mut self.voices {
                v.add(dt32, f);
            }
            self.random = self.random.wrapping_mul(1664525).wrapping_add(1013904223);
            let noise = (self.random as i32) as f32 / 2147483648.;
            let hit =
                (noise - self.prev) * self.hat + (self.kick * 31.416).sin() * self.kick * 0.079;
            self.prev = noise;
            self.hat *= 1. - dt32 * 36.;
            self.kick *= 1. - dt32 * 12.;
            let echo = self.echo[(self.cursor + 65536 - delay) & 65535];
            self.filter.left += (echo.right - self.filter.left) * 0.22;
            self.filter.right += (echo.left - self.filter.right) * 0.22;
            let wet = Frame::new(
                f.left + self.filter.left * 0.45,
                f.right + self.filter.right * 0.45,
            );
            self.echo[self.cursor] = wet;
            self.cursor = (self.cursor + 1) & 65535;
            *f = Frame::new((hit + wet.left) * self.gate, (hit + wet.right) * self.gate);
        }
    }
}
pub struct Fader(Arc<AtomicU8>);
impl Fader {
    pub fn set(&self, cue: Cue) {
        self.0.store(cue as u8, Ordering::Relaxed);
    }
}
impl SoundData for Score {
    type Error = std::convert::Infallible;
    type Handle = Fader;
    fn into_sound(self) -> Result<(Box<dyn Sound>, Fader), Self::Error> {
        let handle = Fader(self.remote.clone());
        Ok((Box::new(self), handle))
    }
}
impl Sound for Score {
    fn process(&mut self, out: &mut [Frame], dt: f64, _: &Info) {
        self.render(
            Cue::LIST[self.remote.load(Ordering::Relaxed) as usize],
            out,
            dt,
        );
    }
    fn finished(&self) -> bool {
        Arc::strong_count(&self.remote) == 1
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn score_is_stereo_bounded_and_fades_independently() {
        let mut s = Score::default();
        let mut buffer = vec![Frame::ZERO; 48000];
        for cue in Cue::LIST.into_iter().skip(1) {
            s.render(cue, &mut buffer, 1. / 48000.);
            assert!(buffer.iter().any(|x| (x.left - x.right).abs() > 0.005));
            assert!(buffer
                .iter()
                .all(|x| x.left.abs() < 0.8 && x.right.abs() < 0.8));
        }
        s.render(Cue::Off, &mut buffer, 1. / 48000.);
        assert_eq!(buffer.last(), Some(&Frame::ZERO));
    }
}
