// SPDX-License-Identifier: GPL-3.0-or-later
//! The bridge console owns one live sortie. Back opens a suspended recall panel.
use super::*;
use crate::Color;
use company_game::night::{Bus, Drone, Event, Station, FERRY};
#[path = "crawler.rs"]
mod crawler;
use company_game::belt::{dot, price, Case, Lock, Sortie, Vessel, CONTACTS, DOCK};
use crawler::{BUS, ROUTE};

const VOID: Color = [5, 12, 21, 255];
const ICE: Color = [129, 211, 246, 255];
const PANEL: Color = [18, 34, 46, 255];
const RETURN: Rect = rect(9, 7, 86, 29);
const TUG: Rect = rect(17, 49, 216, 75);
const CUTTER: Rect = rect(244, 49, 216, 75);
const UNION: Rect = rect(17, 171, 216, 36);
const SELL: Rect = rect(244, 171, 216, 36);
const TARGET: Rect = rect(374, 7, 96, 32);
const AUTO: Rect = rect(374, 45, 96, 33);
const HOME: Rect = rect(374, 84, 96, 33);
const STOP: Rect = rect(374, 123, 96, 33);
const TOOL: Rect = rect(364, 162, 106, 45);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Key {
    Back,
    Ferry,
    Power,
    Use(Option<Station>),
    Scan,
    Detach,
    Rail,
    Launch(Vessel),
    Sign(Case),
    Next,
    Auto,
    Home,
    Brake,
    Cut,
    Moor,
    Abandon,
}
fn inside(r: Rect, p: [f32; 2]) -> bool {
    (r.x as f32..(r.x + r.w) as f32).contains(&p[0])
        && (r.y as f32..(r.y + r.h) as f32).contains(&p[1])
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Signal {
    Burn,
    Beam,
    Winch,
    Cargo,
    Impact,
    Ring,
}

#[derive(Default)]
pub(super) struct Helm {
    pub signal: Option<Signal>,
    repeat: u8,
    bell: u8,
    detach: bool,
    flight: Option<Sortie>,
    stick: Option<(i32, [f32; 2])>,
    look: Option<(i32, [f32; 2])>,
    press: Option<(i32, Key)>,
    pub paused: bool,
    confirm: Option<Case>,
}

impl Helm {
    pub fn drone(&self) -> Option<&Drone> {
        self.flight.as_ref()?.recovery.drone.as_ref()
    }
    pub fn camera(&self) -> Camera {
        if let Some(d) = self.drone() {
            return Camera {
                x: d.x,
                y: d.y,
                z: 1.18 + 0.011 * (d.elapsed * 3.).sin(),
                yaw: d.yaw,
                pitch: d.pitch,
                roll: 0.,
            };
        }
        if let Some(s) = &self.flight {
            let [x, y, z] = s.position;
            Camera {
                x,
                y,
                z,
                yaw: s.yaw,
                pitch: s.pitch,
                roll: 0.,
            }
        } else {
            Camera {
                x: 0.,
                y: -2.,
                z: 0.,
                yaw: 0.,
                pitch: 0.1,
                roll: 0.,
            }
        }
    }
    pub fn depleted(&self, t: &Terminal) -> u8 {
        if let Some(d) = self.drone() {
            return d.flags();
        }
        self.flight
            .as_ref()
            .map_or(t.payroll.belt.left, Sortie::left)
            .into_iter()
            .enumerate()
            .fold(0, |bits, (i, n)| bits | (u8::from(n == 0) << i))
    }
    fn hit(&self, t: &Terminal, p: [f32; 2]) -> Option<Key> {
        let hit = |r| inside(r, p);
        if hit(RETURN) {
            return Some(Key::Back);
        }
        if self.paused {
            return if hit(SELL) {
                Some(Key::Abandon)
            } else if hit(UNION) {
                Some(Key::Back)
            } else {
                None
            };
        }
        if let Some(s) = &self.flight {
            if let Some(d) = &s.recovery.drone {
                return [
                    (TARGET, Key::Power),
                    (AUTO, Key::Scan),
                    (HOME, Key::Rail),
                    (STOP, Key::Detach),
                    (TOOL, Key::Use(d.station())),
                ]
                .into_iter()
                .find_map(|(r, k)| hit(r).then_some(k));
            }
            if hit(ROUTE) && !s.recovery.spent {
                return Some(Key::Ferry);
            }
            if hit(BUS)
                && (s.target == FERRY
                    || s.recovery.sample.is_some()
                    || s.recovery.bus != Bus::Drive)
            {
                return Some(Key::Power);
            }
            return [
                (TARGET, Key::Next),
                (AUTO, Key::Auto),
                (HOME, Key::Home),
                (STOP, Key::Brake),
                (
                    TOOL,
                    if s.target == DOCK {
                        Key::Moor
                    } else {
                        Key::Cut
                    },
                ),
            ]
            .into_iter()
            .find_map(|(r, k)| hit(r).then_some(k));
        }
        if hit(TUG) {
            Some(Key::Launch(Vessel::Tug))
        } else if hit(CUTTER) {
            Some(Key::Launch(Vessel::Cutter))
        } else if t.payroll.belt.ready() && hit(UNION) {
            Some(Key::Sign(Case::Passenger))
        } else if t.payroll.belt.ready() && hit(SELL) {
            Some(Key::Sign(Case::Company))
        } else {
            None
        }
    }
    pub fn down(&mut self, t: &Terminal, id: i32, p: [f32; 2]) {
        if let Some(k) = self.hit(t, p) {
            self.press.get_or_insert((id, k));
        } else if self.flight.is_some() && !self.paused {
            if p[0] < 116. && p[1] > 95. {
                self.stick.get_or_insert((id, Ship::axis(p)));
            } else {
                self.look.get_or_insert((id, p));
            }
        }
    }
    pub fn moved(&mut self, id: i32, p: [f32; 2], scale: f32) {
        if let Some((_, axis)) = self.stick.as_mut().filter(|(owner, _)| *owner == id) {
            *axis = Ship::axis(p);
        }
        if let (Some((_, last)), Some(s)) = (
            self.look.as_mut().filter(|(owner, _)| *owner == id),
            &mut self.flight,
        ) {
            let k = scale * hud::LOOK_RADIANS_PER_PIXEL;
            if *last != p {
                s.turn((p[0] - last[0]) * k, (p[1] - last[1]) * k);
                *last = p;
            }
        }
        if self.press == Some((id, Key::Cut)) && !inside(TOOL, p) {
            self.press = None;
        }
    }
    pub fn up(&mut self, t: &mut Terminal, id: i32, p: [f32; 2]) {
        if self.stick.is_some_and(|(owner, _)| owner == id) {
            self.stick = None;
        }
        if self.look.is_some_and(|(owner, _)| owner == id) {
            self.look = None;
        }
        let Some((_, k)) = self.press.filter(|(owner, _)| *owner == id) else {
            return;
        };
        self.press = None;
        if self.hit(t, p) != Some(k) {
            return;
        }
        if k != Key::Detach {
            self.detach = false;
        }
        match k {
            Key::Back => {
                self.cancel();
                t.back();
            }
            Key::Abandon => {
                self.cancel();
                t.arrive();
            }
            Key::Sign(c) => {
                if self.confirm == Some(c) {
                    t.payroll.file_case(c);
                    self.confirm = None;
                } else {
                    self.confirm = Some(c);
                }
            }
            Key::Launch(v) => {
                if let Some(s) = t.payroll.undock(v) {
                    self.cancel();
                    self.flight = Some(s);
                    t.screen = Screen::Orbit;
                }
            }
            _ => {
                if let Some(s) = &mut self.flight {
                    match k {
                        Key::Power => {
                            s.recovery.bus = s.recovery.bus.next();
                            self.signal = Some(Signal::Winch);
                        }
                        Key::Ferry if s.at_ferry() => {
                            if s.deploy() {
                                self.stick = None;
                                self.look = None;
                                self.signal = Some(Signal::Cargo);
                            }
                        }
                        Key::Ferry => {
                            s.select(FERRY);
                            s.auto = true;
                            s.brake = false;
                        }
                        Key::Rail => {
                            if let Some(d) = &mut s.recovery.drone {
                                d.returning = !d.returning;
                                self.stick = None;
                            }
                        }
                        Key::Detach if !self.detach => self.detach = true,
                        Key::Detach | Key::Use(_) | Key::Scan => {
                            let event = match k {
                                Key::Use(_) => s.operate(),
                                Key::Scan => s.recovery.scan(),
                                _ => s.recovery.abort(),
                            };
                            self.detach = false;
                            if s.recovery.drone.is_none() {
                                self.stick = None;
                                self.look = None;
                            }
                            self.signal = Some(match event {
                                Event::Lost | Event::Shock => Signal::Impact,
                                Event::Switch => Signal::Winch,
                                Event::Scanned => Signal::Beam,
                                Event::Blocked => return,
                                _ => Signal::Cargo,
                            });
                        }
                        Key::Next => s.select((s.target + 1) % CONTACTS.len()),
                        Key::Home => {
                            s.select(DOCK);
                            s.auto = true;
                            s.brake = false;
                        }
                        Key::Auto => s.steer(),
                        Key::Brake => s.stop(),
                        Key::Moor if t.payroll.moor(s).is_some() => {
                            t.receipt = None;
                            t.arrive();
                        }
                        _ => (),
                    }
                }
            }
        }
    }
    pub fn cancel(&mut self) {
        self.stick = None;
        self.look = None;
        self.press = None;
        self.confirm = None;
        self.detach = false;
        self.signal = None;
        self.repeat = 0;
    }
    pub fn tick(&mut self) {
        if self.paused {
            return;
        }
        if let Some(s) = &mut self.flight {
            let (old, load, bump) = (s.velocity, s.tonnes(), s.bump);
            let beam = s.cutting;
            let shock = s.recovery.drone.as_ref().map(|d| d.shock);
            s.tick(
                self.stick.map_or([0.; 2], |(_, a)| a),
                self.press.is_some_and(|(_, k)| k == Key::Cut),
            );
            if let Some(old) = shock {
                self.repeat = self.repeat.saturating_sub(1);
                if let Some(d) = &s.recovery.drone {
                    self.bell = self.bell.saturating_sub(1);
                    if d.shock > old {
                        self.signal = Some(Signal::Impact);
                    } else if d.open && !d.tape && !s.recovery.all_calls && self.bell == 0 {
                        self.signal = Some(Signal::Ring);
                        self.bell = 208;
                    } else if self.repeat == 0
                        && (self.stick.is_some() || d.returning)
                        && s.recovery.bus == Bus::Drive
                    {
                        self.signal = Some(Signal::Burn);
                        self.repeat = 32;
                    }
                } else {
                    self.signal = Some(Signal::Impact);
                    self.stick = None;
                    self.look = None;
                    self.press = None;
                    self.detach = false;
                }
                return;
            }
            // Sound travels through the hull. Re-trigger short motor grains
            // only while the drive is accelerating or the tool is working.
            self.repeat = self.repeat.saturating_sub(1);
            let thrust = old
                .iter()
                .zip(s.velocity)
                .any(|(a, b)| (a - b).abs() > 0.0006);
            let next = if s.bump > bump {
                Some(Signal::Impact)
            } else if s.tonnes() > load {
                Some(Signal::Cargo)
            } else if s.cutting && (!beam || self.repeat == 0) {
                Some(if s.target == 3 {
                    Signal::Winch
                } else {
                    Signal::Beam
                })
            } else if !s.cutting && thrust && self.repeat == 0 {
                Some(Signal::Burn)
            } else {
                None
            };
            if let Some(cue) = next {
                self.signal = Some(cue);
                self.repeat = if cue == Signal::Cargo { 12 } else { 32 };
            }
        }
    }
    fn key(&self, p: &mut Paint<'_>, r: Rect, k: Key, label: &str, c: Color) {
        let pressed = self.press.is_some_and(|(_, a)| a == k);
        p.dim(r, if pressed { c } else { VOID }, 228);
        p.fill(rect(r.x, r.y, r.w, 2), c);
        p.text(
            r.x + r.w.saturating_sub(label.chars().count() * 8) / 2,
            r.y + r.h / 2 - 4,
            label,
            if pressed { VOID } else { c },
        );
    }
    pub fn overlay(&self, t: &Terminal, p: &mut Paint<'_>) {
        let Some(s) = &self.flight else {
            self.chart(t, p);
            return;
        };
        if let Some(d) = &s.recovery.drone {
            self.feed(p, s, d);
        } else {
            self.instruments(t, p, s);
            self.flight_keys(p, s);
        }
        if self.paused {
            p.dim(rect(0, 0, 480, 216), VOID, 234);
            self.key(p, RETURN, Key::Back, "< НАЗАД", TEAL);
            p.text(32, 68, "АВАРИЙНАЯ БУКСИРОВКА", AMBER);
            p.text(32, 93, "БУКСИР СБРОСИТ ГРУЗ. ВЫРУЧКИ НЕ БУДЕТ.", WHITE);
            p.text(32, 113, "ДЛЯ ПРОДАЖИ ВЕРНИСЬ СВОИМ ХОДОМ.", WHITE);
            self.key(p, UNION, Key::Back, "ПРОДОЛЖИТЬ ПОЛЁТ", TEAL);
            self.key(p, SELL, Key::Abandon, "СБРОСИТЬ И УЙТИ", RED);
        }
    }
    fn chart(&self, t: &Terminal, p: &mut Paint<'_>) {
        let belt = &t.payroll.belt;
        p.dim(rect(0, 0, 480, 216), VOID, 183);
        self.key(p, RETURN, Key::Back, "< РУБКА", TEAL);
        p.text(111, 10, "ПОЯС ОЛОВА    /    ВЫБЕРИ СУДНО", WHITE);
        p.text(
            111,
            26,
            &format!("СЕКТОР {:02}    СЧЁТ {} КР", belt.sector, t.payroll.cash),
            AMBER,
        );
        for (r, v, ink, name, stats) in [
            (TUG, Vessel::Tug, AMBER, "ПТ-6   ПОЛСТАВКИ", "12 Т   23 М/С"),
            (CUTTER, Vessel::Cutter, ICE, "СК-2   СТРИЖ", "6 Т    36 М/С"),
        ] {
            p.dim(r, PANEL, 233);
            p.fill(rect(r.x, r.y, r.w, 2), ink);
            let x = r.x + 10;
            p.text(x, 61, name, WHITE);
            p.text(x, 81, stats, ink);
            p.text(
                x,
                103,
                if v == Vessel::Tug {
                    "БУКСИР / СТАРТ >"
                } else {
                    "РЕЗАК / СТАРТ >"
                },
                ink,
            );
            model(p, r.x + 176, 87, v, ink);
        }
        p.text(
            18,
            135,
            &format!(
                "ДЕЛО 06   /   ТОТ, КТО ДЕРЖИТ ВЕСЫ    {} / 4",
                belt.clues.count_ones()
            ),
            AMBER,
        );
        if belt.ready() {
            p.text(
                18,
                152,
                "ВАРЯ ОБНУЛИЛА СЕБЯ РАДИ ПАРОМА. ВЕРНУТЬ ЕЁ ЧЕРЕЗ НИКУ?",
                WHITE,
            );
            for (r, c, title) in [
                (UNION, Case::Passenger, "НИКЕ / ЛЁД ПО 55"),
                (SELL, Case::Company, "КОМПАНИИ / 320 КР"),
            ] {
                self.key(
                    p,
                    r,
                    Key::Sign(c),
                    if self.confirm == Some(c) {
                        "ПОДТВЕРДИТЬ >"
                    } else {
                        title
                    },
                    if c == Case::Passenger { TEAL } else { AMBER },
                );
            }
        } else {
            let msg = match belt.ruling {
                Case::Open => "СДАЙ ПО ОБРАЗЦУ КАЖДОГО ГРУЗА. НИКА СРАВНИТ КЛЕЙМА.",
                Case::Passenger => "ВАРЯ В СПИСКЕ ЖИВЫХ. ЛЁД ДЛЯ ВАННЫ ПО 55 КР.",
                Case::Company => "АКТ ВЫКУПЛЕН. ВМЕСТО ИМЕНИ СНОВА ТАРА.",
            };
            p.text(18, 151, msg, WHITE);
            for (i, c) in CONTACTS[..4].iter().enumerate() {
                let x = 18 + i * 113;
                p.fill(
                    rect(x, 169, 102, 2),
                    if belt.clues & (1 << i) != 0 {
                        TEAL
                    } else {
                        MUTED
                    },
                );
                p.text(x, 178, if i == 3 { "УТИЛЬ" } else { c.name }, WHITE);
                p.text(
                    x,
                    193,
                    &format!(
                        "{} X {} КР",
                        belt.left[i],
                        price(i, belt.ruling == Case::Passenger)
                    ),
                    ICE,
                );
            }
        }
    }
}
fn model(p: &mut Paint<'_>, x: usize, y: usize, v: Vessel, ink: Color) {
    for j in 0..46 {
        let w = if v == Vessel::Tug {
            if j < 7 {
                8 + j
            } else if j < 37 {
                14
            } else {
                10
            }
        } else {
            (j / 2 + 1).min(18)
        };
        p.fill(
            rect(x - w, y + j - 23, 2 * w, 1),
            if j < 8 { WHITE } else { MUTED },
        );
        p.fill(rect(x - w, y + j - 23, w, 1), [79, 99, 117, 255]);
    }
    for x in [x - 16, x + 9] {
        p.fill(rect(x, y - 7, 7, 26), ink);
        p.fill(rect(x, y + 15, 7, 8), VOID);
        p.fill(rect(x + 1, y + 22, 5, 4), ICE);
    }
    p.fill(rect(x - 4, y - 12, 8, 18), PANEL);
    p.fill(rect(x - 3, y - 9, 6, 6), TEAL);
}

fn segment(p: &mut Paint<'_>, a: [f32; 2], b: [f32; 2], c: Color, w: usize) {
    let dx = b[0] - a[0];
    let dy = b[1] - a[1];
    let steps = dx.abs().max(dy.abs()).ceil().max(1.) as usize;
    for i in 0..=steps {
        let k = i as f32 / steps as f32;
        let x = a[0] + dx * k;
        let y = a[1] + dy * k;
        if x >= 0. && y >= 0. {
            p.fill(rect(x as usize, y as usize, w, w), c);
        }
    }
}

impl Helm {
    fn instruments(&self, t: &Terminal, p: &mut Paint<'_>, s: &Sortie) {
        let id = s.target;
        let contact = CONTACTS[id];
        let [r, g, b] = contact.tint;
        let tint = [r, g, b, 255];
        let accent = if s.vessel == Vessel::Tug { AMBER } else { ICE };
        let lock = s.lock();
        // The lower windshield, with a brace and an emitter at either side.
        for i in 0..60 {
            let span = if s.vessel == Vessel::Tug {
                166 - i * 2
            } else {
                118 - i
            };
            for x in [0, 480 - span] {
                p.fill(rect(x, 156 + i, span, 1), VOID);
                let x = if x == 0 { span - 6 } else { x };
                p.fill(rect(x, 156 + i, 5, 1), [66, 77, 84, 255]);
            }
        }
        for x in [126, 332] {
            p.fill(rect(x, 156, 22, 18), PANEL);
            p.fill(rect(x + 3, 156, 16, 3), accent);
            p.fill(rect(x + 8, 151, 6, 5), MUTED);
        }
        p.dim(rect(0, 0, 480, 4), PANEL, 255);
        p.dim(rect(103, 6, 264, 30), VOID, 216);
        p.text(
            110,
            10,
            &format!(
                "{}  /  {}  {:.0} М",
                s.vessel.name(),
                contact.name,
                s.range() * 10.
            ),
            tint,
        );
        p.text(
            110,
            23,
            &format!(
                "{:.1} М/С   ТРЮМ {}/{} Т",
                s.speed() * 10.,
                s.tonnes(),
                s.vessel.hold()
            ),
            WHITE,
        );
        self.key(p, RETURN, Key::Back, "ПАУЗА", MUTED);
        self.key(p, TARGET, Key::Next, "ЦЕЛЬ >", tint);
        self.key(
            p,
            AUTO,
            Key::Auto,
            if s.auto {
                "АВТО ВКЛ"
            } else {
                "ПОДХОД"
            },
            if s.auto { AMBER } else { TEAL },
        );
        self.key(p, HOME, Key::Home, "К ДОКУ", TEAL);
        self.key(
            p,
            STOP,
            Key::Brake,
            "ТОРМОЗ",
            if s.brake { AMBER } else { WHITE },
        );
        self.key(
            p,
            TOOL,
            if id == DOCK { Key::Moor } else { Key::Cut },
            if id == DOCK {
                "СТЫКОВКА"
            } else if id == 3 {
                "ЛЕБЁДКА"
            } else {
                "РЕЗАК"
            },
            if matches!(lock, Lock::Ready | Lock::Berth) {
                AMBER
            } else {
                MUTED
            },
        );
        let (sn, cs) = s.yaw.sin_cos();
        let (sp, cp) = s.pitch.sin_cos();
        let d = s.vector(id);
        let right = dot(d, [cs, -sn, 0.]);
        let up = dot(d, [-sn * sp, -cs * sp, cp]);
        let z = dot(s.aim(), d);
        let k = 148.65 / z.max(0.01);
        let (dx, dy) = (right * k, -up * k);
        let projected = z > 0. && dx.abs() < 113. && dy.abs() < 61.;
        let aim = if projected {
            [240. + dx, 108. + dy]
        } else {
            let angle = if z < 0. && right.abs() < 0.001 {
                0.
            } else {
                (-up).atan2(right)
            };
            [240. + angle.cos() * 104., 108. + angle.sin() * 51.]
        };
        p.ring(aim, if projected { 10. } else { 5. }, 1.5, tint, 225);
        if !projected {
            p.ring(aim, 3., 3., tint, 238);
        }
        p.ring([240., 108.], 2., 2., WHITE, 235);
        for x in [223, 251] {
            p.fill(rect(x, 108, 7, 1), WHITE);
        }
        // Scope is ship-relative. The central marker also responds to pitch.
        p.ring([54., 74.], 34., 34., VOID, 178);
        p.ring([54., 74.], 33., 1., MUTED, 185);
        p.ring([54., 74.], 18., 1., MUTED, 118);
        p.fill(rect(53, 70, 2, 6), WHITE);
        for i in 0..=DOCK {
            let [x, y, _] = s.vector(i);
            let (x, y) = (
                54. + (x * cs - y * sn) * 1.75,
                74. - (x * sn + y * cs) * 1.75,
            );
            p.ring(
                [x, y],
                2.,
                2.,
                if i == id {
                    tint
                } else if i == DOCK {
                    TEAL
                } else {
                    WHITE
                },
                240,
            );
            if i == id {
                p.ring([x, y], 5., 1., tint, 230);
            }
        }
        p.ring(STICK, 42., 42., VOID, 145);
        p.ring(STICK, 42., 1.5, TEAL, 189);
        let [x, y] = self.stick.map_or([0., 0.], |(_, a)| a);
        p.ring([60. + 28. * x, 158. - 28. * y], 10., 10., TEAL, 207);
        if s.cutting && id == 3 {
            // Moving bands on the tow lines lead away from the ferry.
            for x in [137., 343.] {
                let along = |u: f32| [aim[0] + (x - aim[0]) * u, aim[1] + (155. - aim[1]) * u];
                segment(p, aim, along(1.), PANEL, 3);
                for j in 0..10 {
                    let u = (j as f32 / 10. + s.time * 0.47).fract();
                    segment(p, along(u), along((u + 0.052).min(1.)), tint, 2);
                }
            }
            p.ring(aim, 6., 2., WHITE, 240);
        } else if s.cutting {
            for x in [137., 343.] {
                segment(p, [x, 155.], aim, tint, 2);
                segment(p, [x, 155.], aim, WHITE, 1);
            }
            for i in 0..17 {
                let phase = i as f32 * 2.41;
                let l = (s.time * 2.7 + phase).fract() * 18.;
                segment(
                    p,
                    aim,
                    [aim[0] + phase.sin() * l, aim[1] + phase.cos() * l],
                    if i % 3 == 0 { WHITE } else { tint },
                    1,
                );
            }
        }
        let status = if s.at_ferry() && !s.recovery.spent && !s.cutting && s.flash <= 0. {
            "ДРОН ИЛИ ЛЕБЁДКА"
        } else if s.bump > 0. {
            "ОТБОЙ / СБРОСЬ СКОРОСТЬ"
        } else if s.flash > 0. {
            "ГРУЗ ЗАХВАЧЕН"
        } else if s.cutting {
            if id == 3 {
                "ПОДЪЁМ УТИЛЯ"
            } else {
                "ДОБЫЧА"
            }
        } else {
            match lock {
                Lock::Ready => {
                    if id == 3 {
                        "УДЕРЖИВАЙ ЛЕБЁДКУ"
                    } else {
                        "УДЕРЖИВАЙ РЕЗАК"
                    }
                }
                Lock::Full => "НЕ ХВАТАЕТ МЕСТА В ТРЮМЕ",
                Lock::Empty => "ПУСТО / СМЕНИ ЦЕЛЬ",
                Lock::Hot => "ПЕРЕГРЕВ / ОХЛАЖДЕНИЕ",
                Lock::Berth => "МОЖНО СТЫКОВАТЬСЯ",
                _ if s.auto => "АВТОПОДХОД",
                Lock::Fast => "СБРОСЬ СКОРОСТЬ",
                Lock::Far => "ДАЙ ТЯГУ ИЛИ ЖМИ ПОДХОД",
                Lock::Aim => "НАВЕДИСЬ НА МЕТКУ",
            }
        };
        p.dim(rect(115, 165, 240, 48), VOID, 236);
        p.text(
            235 - status.chars().count() * 4,
            171,
            status,
            if s.bump > 0. || lock == Lock::Hot {
                RED
            } else {
                accent
            },
        );
        let detail = if id == DOCK {
            format!(
                "ВЫРУЧКА {} КР",
                s.cargo()
                    .into_iter()
                    .enumerate()
                    .map(|(i, q)| i64::from(q) * price(i, t.payroll.belt.ruling == Case::Passenger))
                    .sum::<i64>()
            )
        } else {
            format!(
                "{} ШТ   {} Т / {} КР",
                s.left()[id],
                contact.mass,
                price(id, t.payroll.belt.ruling == Case::Passenger)
            )
        };
        p.text(235 - detail.chars().count() * 4, 184, &detail, WHITE);
        for (x, v, c) in [(124, s.progress, tint), (240, s.heat, RED)] {
            p.fill(rect(x, 199, 106, 4), PANEL);
            p.fill(rect(x, 199, (106. * v.min(1.)) as usize, 4), c);
        }
    }
}
