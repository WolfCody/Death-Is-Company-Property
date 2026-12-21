// SPDX-License-Identifier: GPL-3.0-or-later
//! Per-sortie trauma, supplies, and armour. Effects and quantities are fictional game mechanics.
pub const PARTS: usize = 7;
pub const HEAD: usize = 0;
pub const CHEST: usize = 1;
pub const CORE: usize = 2;
pub const LEFT_ARM: usize = 3;
pub const RIGHT_ARM: usize = 4;
pub const LEFT_LEG: usize = 5;
pub const RIGHT_LEG: usize = 6;
const CAP: [f32; PARTS] = [38., 85., 64., 46., 46., 58., 58.];
pub const KITS: usize = 5;
pub const MED_FIELDS: usize = 46;
const DURATION: [f32; KITS] = [1.65, 2.35, 1.15, 0.95, 1.05];
const MAX_STOCK: [u8; KITS] = [12, 6, 6, 4, 4];
const ARMOUR_CAP: [f32; 3] = [53., 108., 108.];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Plate {
    Helmet,
    Front,
    Back,
}

impl Plate {
    const fn covers(self, part: usize) -> bool {
        match self {
            Self::Helmet => part == HEAD,
            Self::Front | Self::Back => part == CHEST,
        }
    }

    const fn feedback(self) -> f32 {
        (self as u8 + 1) as f32
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Action {
    part: usize,
    kit: usize,
    left: f32,
    duration: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Condition {
    tissue: [f32; PARTS],
    leak: [f32; PARTS],
    fractured: [bool; PARTS],
    armour: [f32; 3],
    last_plate: Option<Plate>,
    blood: f32,
    pain: f32,
    shock: f32,
    breath: f32,
    relief: f32,
    adrenaline: f32,
    clot_support: f32,
    pulse: f32,
    phase: f32,
    strained: bool,
    fed: bool,
    kit: [u8; KITS],
    action: Option<Action>,
    impact: f32,
    last_part: usize,
    last_source: u64,
}
impl Default for Condition {
    fn default() -> Self {
        Self {
            tissue: CAP,
            leak: [0.; PARTS],
            fractured: [false; PARTS],
            armour: [35., 72., 72.],
            last_plate: None,
            blood: 100.,
            pain: 0.,
            shock: 0.,
            breath: 100.,
            relief: 0.,
            adrenaline: 0.,
            clot_support: 0.,
            pulse: 68.,
            phase: 0.,
            strained: false,
            fed: false,
            kit: [4, 2, 2, 0, 0],
            action: None,
            impact: 0.,
            last_part: CHEST,
            last_source: 0,
        }
    }
}

impl Condition {
    /// A single monotonically non-increasing projection for the old death/spectator code.
    pub fn hypoxia(&mut self, dt: f32) {
        if dt.is_finite() && dt > 0. {
            self.breath = 0.;
            self.tissue[CHEST] = (self.tissue[CHEST] - dt * 6.).max(0.);
        }
    }
    pub fn vitality(&self) -> i32 {
        if self.tissue[HEAD] <= 0. || self.tissue[CHEST] <= 0. || self.blood <= 22. {
            return 0;
        }
        let whole = self.tissue.iter().sum::<f32>() / CAP.iter().sum::<f32>();
        let critical = (self.tissue[HEAD] / CAP[HEAD]).min(self.tissue[CHEST] / CAP[CHEST]);
        (100. * (0.55 * whole + 0.45 * critical).min((self.blood - 22.) / 78.))
            .ceil()
            .clamp(1., 100.) as i32
    }
    /// A hot meal improves recovery between sprints for this body only.
    pub fn feed(&mut self) {
        self.fed = true;
    }

    /// Single-use dock kit. Does not heal wounds or stop bleeding.
    pub fn reinforce(&mut self) {
        self.armour = ARMOUR_CAP;
    }

    pub fn stock(&self, kit: usize) -> u8 {
        self.kit.get(kit).copied().unwrap_or(0)
    }

    pub fn restock_room(&self, kit: usize) -> u8 {
        MAX_STOCK.get(kit).map_or(0, |&cap| cap - self.stock(kit))
    }

    pub fn restock(&mut self, kit: usize, count: u8) {
        let added = count.min(self.restock_room(kit));
        if let Some(stock) = self.kit.get_mut(kit) {
            *stock += added;
        }
    }

    #[cfg(test)]
    fn wound(&mut self, part: usize, force: f32, source: u64) {
        let plate = match part {
            HEAD => Some(Plate::Helmet),
            CHEST => Some(Plate::Front),
            _ => None,
        };
        self.impact_at(part, plate, force, source);
    }

    pub fn impact_at(&mut self, part: usize, plate: Option<Plate>, force: f32, source: u64) {
        if part >= PARTS || !force.is_finite() || force <= 0. || self.vitality() == 0 {
            return;
        }
        self.action = None;
        self.impact = 1.;
        self.last_part = part;
        self.last_source = source;
        self.last_plate = plate.filter(|p| p.covers(part) && self.armour[*p as usize] > 0.);
        let mut through = force;
        if let Some(plate) = self.last_plate {
            let durability = &mut self.armour[plate as usize];
            let blocked = durability.min(force * 0.92);
            *durability -= blocked;
            through -= blocked;
        }
        self.tissue[part] = (self.tissue[part] - through).max(0.);
        if through > 6. {
            self.leak[part] =
                (self.leak[part] + through * if part == CORE { 0.046 } else { 0.026 }).min(1.85);
        }
        if part >= LEFT_ARM && (through >= 21. || self.tissue[part] < CAP[part] * 0.45) {
            self.fractured[part] = true;
        }
        self.pain = (self.pain + through * 1.08).min(100.);
        self.shock = (self.shock + through * 1.5 + (force - through) * 0.35).min(100.);
        self.breath = (self.breath - through * if part == CHEST { 1.7 } else { 0.48 }).max(0.);
    }
    pub fn source(&self) -> u64 {
        self.last_source
    }
    pub const fn treating(&self) -> bool {
        self.action.is_some()
    }
    pub fn cancel(&mut self) {
        self.action = None;
    }
    fn can_use(&self, part: usize, kit: usize) -> bool {
        part < PARTS
            && kit < KITS
            && self.kit[kit] > 0
            && match kit {
                0 => self.leak[part] > 0.,
                1 => self.fractured[part],
                2 => self.pain > 3. && self.relief < 1.,
                3 => {
                    self.adrenaline <= 0.
                        && (self.pain > 3. || self.breath < 92. || self.shock > 5.)
                }
                4 => self.clot_support <= 0. && self.leak.iter().any(|&v| v > 0.),
                _ => false,
            }
    }
    /// Positive commands select a kit and body zone. No item is debited until completion.
    pub fn request(&mut self, cmd: i32) {
        if cmd == -1 {
            self.cancel();
            return;
        }
        if cmd <= 0 || self.treating() || self.vitality() == 0 {
            return;
        }
        let (kit, part) = (((cmd - 1) as usize) / PARTS, ((cmd - 1) as usize) % PARTS);
        if self.can_use(part, kit) {
            let duration =
                DURATION[kit] * (1. + 0.14 * self.loss(LEFT_ARM) + 0.17 * self.loss(RIGHT_ARM));
            self.action = Some(Action {
                kit,
                part,
                left: duration,
                duration,
            });
        }
    }
    fn active_pain(&self) -> f32 {
        self.pain
            * if self.relief > 0. {
                0.25
            } else if self.adrenaline > 0. {
                0.5
            } else {
                1.
            }
    }
    fn loss(&self, index: usize) -> f32 {
        1. - self.tissue[index] / CAP[index] + if self.fractured[index] { 0.6 } else { 0. }
    }
    pub fn movement(&self) -> f32 {
        let legs = self.loss(LEFT_LEG) + self.loss(RIGHT_LEG);
        let slow = (1. - 0.225 * legs - self.active_pain() * 0.0016 - (100. - self.blood) * 0.0025)
            .max(0.32);
        if self.treating() {
            slow * 0.35
        } else {
            slow
        }
    }
    pub fn can_run(&self) -> bool {
        !self.treating()
            && !self.fractured[LEFT_LEG]
            && !self.fractured[RIGHT_LEG]
            && !self.strained
            && self.blood > 48.
    }
    pub fn tremor(&self) -> f32 {
        self.loss(LEFT_ARM) * 0.38
            + self.loss(RIGHT_ARM) * 0.55
            + self.active_pain() * 0.006
            + self.shock * 0.004
            + self.faintness() * 0.37
            + (100. - self.breath) * 0.005
    }
    fn faintness(&self) -> f32 {
        ((62. - self.blood) / 45. + self.shock * 0.003 + self.loss(HEAD) * 0.21).clamp(0., 1.)
    }

    /// Extra HUD telemetry: the pulse phase is simulated, not linked to rendering FPS.
    pub fn monitor(&self) -> [f32; 4] {
        [
            self.pulse,
            self.phase,
            self.faintness(),
            self.strained as u8 as f32,
        ]
    }

    fn priority(&self) -> usize {
        let mut part = self.last_part;
        for (i, rate) in self.leak.iter().enumerate() {
            if *rate > self.leak[part] {
                part = i;
            }
        }
        part
    }

    pub fn step(&mut self, dt: f32, running: bool) {
        if self.vitality() == 0 {
            self.cancel();
            return;
        }
        let rate = self.leak.iter().sum::<f32>();
        let suppressed = dt.min(self.clot_support);
        let loss = rate * (dt - suppressed * 0.70);
        self.blood = (self.blood - loss * if running { 1.42 } else { 1. }).max(0.);
        self.clot_support = (self.clot_support - dt).max(0.);
        self.adrenaline = (self.adrenaline - dt).max(0.);
        self.impact = (self.impact - dt * 2.4).max(0.);
        self.shock = (self.shock - dt * 6.0).max(0.);
        self.relief = (self.relief - dt).max(0.);
        let floor =
            (self.fractured.iter().filter(|&&v| v).count() as f32 * 10. + rate * 4.).min(65.);
        self.pain = (self.pain - dt * 0.76).max(floor);
        let recovery = (10. - self.loss(CHEST) * 5. - self.loss(CORE) * 3.) * self.blood * 0.01;
        let recovery = if self.fed { recovery * 1.25 } else { recovery };
        self.breath = (self.breath + dt * if running { -17. } else { recovery }).clamp(0., 100.);
        if self.vitality() == 0 {
            self.cancel();
            return;
        }
        // Separate thresholds prevent single-frame sprint bursts on exhaustion.
        self.strained = self.breath < if self.strained { 34. } else { 12. };
        let drive = 68.
            + self.shock * 0.49
            + self.active_pain() * 0.24
            + (100. - self.blood) * 0.62
            + (100. - self.breath) * 0.51
            + if running { 32. } else { 0. }
            + if self.adrenaline > 0. { 18. } else { 0. };
        let target = drive.min(188.);
        let gain = if target > self.pulse { 0.94 } else { 0.24 };
        self.pulse += (target - self.pulse) * (dt * gain).min(1.);
        self.phase = (self.phase + self.pulse * dt / 60.).fract();
        if let Some(a) = self.action.as_mut() {
            a.left -= dt;
            if a.left <= 0. {
                self.kit[a.kit] -= 1;
                match a.kit {
                    0 => self.leak[a.part] = 0.,
                    1 => self.fractured[a.part] = false,
                    2 => self.relief = 28.,
                    3 => {
                        self.adrenaline = 14.;
                        self.breath = (self.breath + 28.).min(100.);
                    }
                    4 => self.clot_support = 24.,
                    _ => unreachable!("validated treatment kit"),
                }
                self.action = None;
            }
        }
    }

    /// Seven normalized parts, leak rates, fractures, armour, systemic values and care.
    pub fn write(&self, out: &mut [f32; MED_FIELDS]) {
        for i in 0..PARTS {
            out[i] = self.tissue[i] / CAP[i];
            out[7 + i] = self.leak[i];
            out[14 + i] = self.fractured[i] as u8 as f32;
        }
        out[21..].copy_from_slice(&[
            self.armour[0] / ARMOUR_CAP[0],
            self.armour[1] / ARMOUR_CAP[1],
            self.blood,
            self.active_pain(),
            self.shock,
            self.breath,
            self.relief,
            self.kit[0] as f32,
            self.kit[1] as f32,
            self.kit[2] as f32,
            self.action.map_or(-1., |a| a.kit as f32),
            self.action.map_or(-1., |a| a.part as f32),
            self.action.map_or(0., |a| 1. - a.left / a.duration),
            self.impact,
            self.priority() as f32,
            self.leak.iter().sum(),
            self.vitality() as f32,
            self.movement(),
            self.tremor(),
            self.armour[2] / ARMOUR_CAP[2],
            self.kit[3] as f32,
            self.kit[4] as f32,
            self.adrenaline,
            self.clot_support,
            self.last_plate.map_or(0., Plate::feedback),
        ]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn armour_breaks_and_damage_is_local() {
        let mut p = Condition::default();
        p.wound(CHEST, 24., 7);
        assert!(p.armour[1] < 72. && p.armour[0] == 35. && p.leak[CHEST] == 0.);
        let mut after = p.vitality();
        for _ in 0..6 {
            p.wound(CHEST, 24., 7);
            assert!(p.vitality() <= after);
            after = p.vitality();
        }
        assert_eq!(p.vitality(), 0);
        assert_eq!(p.tissue[CORE], CAP[CORE]);
    }
    #[test]
    fn only_the_equipped_surface_absorbs_damage() {
        let pristine = Condition::default();
        for (part, plate, worn) in [
            (HEAD, Some(Plate::Helmet), Some(0)),
            (CHEST, Some(Plate::Front), Some(1)),
            (CHEST, Some(Plate::Back), Some(2)),
            (HEAD, None, None),
            (CHEST, None, None),
            (CORE, Some(Plate::Front), None),
            (LEFT_ARM, Some(Plate::Front), None),
            (RIGHT_LEG, Some(Plate::Back), None),
        ] {
            let mut p = pristine;
            p.impact_at(part, plate, 18., 1);
            for i in 0..p.armour.len() {
                assert_eq!(p.armour[i] < pristine.armour[i], worn == Some(i));
            }
            assert_eq!(p.leak[part] > 0., worn.is_none());
            assert_eq!(p.last_plate.is_some(), worn.is_some());
        }
        let mut worn = pristine;
        worn.armour[2] = 0.;
        worn.impact_at(CHEST, Some(Plate::Back), 18., 1);
        assert_eq!(worn.tissue[CHEST], CAP[CHEST] - 18.);
        assert_eq!(worn.armour[1], pristine.armour[1]);
    }

    #[test]
    fn injectors_are_finite_and_neither_heals_tissue_or_replaces_blood() {
        let mut p = Condition::default();
        p.restock(3, 10);
        p.restock(4, 1);
        assert_eq!(p.stock(3), 4);
        p.request(1 + 4 * PARTS as i32);
        assert!(!p.treating(), "no bleed yet");
        p.impact_at(LEFT_LEG, None, 24., 1);
        let tissue = p.tissue;
        let wounds = p.leak;
        p.request(1 + 3 * PARTS as i32);
        p.step(0.4, false);
        p.cancel();
        assert_eq!(p.stock(3), 4);
        p.request(1 + 3 * PARTS as i32);
        p.step(1., false);
        assert_eq!(p.stock(3), 3);
        assert!(p.active_pain() < p.pain);
        assert!(!p.can_run(), "stimulant does not fix a fracture");
        p.request(1 + 3 * PARTS as i32);
        assert!(!p.treating(), "effect cannot be stacked");
        p.request(1 + 4 * PARTS as i32);
        p.step(1.1, false);
        assert_eq!(p.stock(4), 0);
        let blood = p.blood;
        p.step(1., false);
        assert!((blood - p.blood - 0.30 * wounds[LEFT_LEG]).abs() < 0.0001);
        p.step(24., false);
        assert_eq!((p.adrenaline, p.clot_support), (0., 0.));
        let blood = p.blood;
        p.step(1., false);
        assert!((blood - p.blood - wounds[LEFT_LEG]).abs() < 0.0001);
        assert_eq!((p.tissue, p.leak), (tissue, wounds));
        assert!(p.fractured[LEFT_LEG]);
    }

    #[test]
    fn stabilizing_does_not_replace_blood_or_regrow_limb() {
        let mut p = Condition::default();
        p.wound(LEFT_LEG, 28., 8);
        assert!(!p.can_run() && p.movement() < 0.8);
        p.request(1 + LEFT_LEG as i32);
        p.step(0.9, false);
        p.wound(RIGHT_ARM, 4., 9);
        assert!(!p.treating() && p.kit[0] == 4 && p.tremor() > 0.);
        p.request(1 + LEFT_LEG as i32);
        p.step(2., false);
        let lost = p.blood;
        assert!(lost < 100. && p.kit[0] == 3);
        p.request(8 + LEFT_LEG as i32);
        p.step(3., false);
        assert_eq!(p.blood, lost);
        assert!(p.can_run() && p.tissue[LEFT_LEG] < CAP[LEFT_LEG]);
        p.request(15);
        p.step(1.2, false);
        assert!(p.relief > 0. && p.active_pain() < p.pain);
        p.step(29., false);
        assert_eq!(p.relief, 0.);
    }
    #[test]
    fn triage_prioritizes_loss_and_exertion_needs_recovery() {
        let mut p = Condition::default();
        for _ in 0..320 {
            p.step(1. / 60., true);
        }
        assert!(p.pulse > 110. && !p.can_run());
        p.step(1., false);
        assert!(!p.can_run());
        p.step(2., false);
        assert!(p.can_run());
        p.wound(CORE, 23., 7);
        p.wound(RIGHT_ARM, 18., 9);
        p.wound(CHEST, 14., 9);
        assert_eq!(p.priority(), CORE);
        p.request(3);
        p.step(2.5, false);
        assert_eq!(p.priority(), RIGHT_ARM);
        assert_eq!(p.kit[0], 3);
    }

    #[test]
    fn bleeding_continues_until_treated_even_without_more_hits() {
        let mut p = Condition::default();
        p.wound(CORE, 29., 42);
        p.request(i32::MAX);
        assert!(!p.treating());
        for _ in 0..4000 {
            p.step(0.02, false);
        }
        assert_eq!((p.vitality(), p.source()), (0, 42));
    }
}
