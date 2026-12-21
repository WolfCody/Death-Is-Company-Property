// SPDX-License-Identifier: GPL-3.0-or-later
//! Helmet glass, inertial controls and lock transponders.
use super::{
    hud::{Paint, HEIGHT, WIDTH},
    rect,
    ship::Signal,
    test_scene::Camera,
    Color, Rect, AMBER, BLACK, RED, TEAL, WHITE,
};
use company_game::{
    drill::Drill,
    eva::{diff, plan, Command, Eva, Input, Status},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Key {
    Menu,
    Up,
    Down,
    Brake,
    Scan,
    Next,
    Approach,
    Use,
    Home,
}
const KEYS: [(Key, Rect); 9] = [
    (Key::Menu, rect(8, 8, 69, 29)),
    (Key::Up, rect(9, 44, 68, 30)),
    (Key::Down, rect(9, 78, 68, 30)),
    (Key::Brake, rect(107, 173, 81, 34)),
    (Key::Scan, rect(393, 8, 78, 33)),
    (Key::Next, rect(393, 46, 78, 33)),
    (Key::Approach, rect(393, 84, 78, 36)),
    (Key::Use, rect(388, 166, 83, 41)),
    (Key::Home, rect(393, 125, 78, 32)),
];
const PAD: [f32; 2] = [55., 159.];
#[derive(Default)]
pub struct Visor {
    stick: Option<(i32, [f32; 2])>,
    look: Option<(i32, [f32; 2])>,
    buttons: [Option<i32>; 9],
    turn: [f32; 2],
    signal: Option<Signal>,
    burn: f32,
}
pub fn camera(e: &Eva) -> Camera {
    Camera {
        x: e.position[0],
        y: e.position[1],
        z: e.position[2],
        yaw: e.yaw,
        pitch: e.pitch,
        roll: 0.,
    }
}
pub fn flags(e: &Eva) -> u8 {
    (0..3).fold(0, |mask, i| {
        mask | (match e.status(i) {
            Status::Unknown => 0,
            Status::Green => 1,
            _ => 2,
        } << (2 * i))
    })
}
fn inside(r: Rect, [x, y]: [f32; 2]) -> bool {
    (r.x as f32..(r.x + r.w) as f32).contains(&x) && (r.y as f32..(r.y + r.h) as f32).contains(&y)
}
impl Visor {
    pub fn cancel(&mut self) {
        *self = Self::default();
    }
    pub fn down(&mut self, id: i32, p: [f32; 2]) {
        if !inside(rect(0, 0, WIDTH, HEIGHT), p) {
            return;
        }
        if let Some(j) = KEYS.iter().position(|(_, r)| inside(*r, p)) {
            if self.buttons[j].is_none() {
                self.buttons[j] = Some(id);
            }
        } else if p[0] < 106. && p[1] > 109. {
            if self.stick.is_none() {
                self.stick = Some((id, [0.; 2]));
                self.moved(id, p, 1.);
            }
        } else if self.look.is_none() {
            self.look = Some((id, p));
        }
    }
    pub fn moved(&mut self, id: i32, p: [f32; 2], sensitivity: f32) {
        if !p.iter().all(|x| x.is_finite()) {
            return;
        }
        if let Some((finger, stick)) = &mut self.stick {
            if *finger == id {
                let x = p[0] - PAD[0];
                let y = PAD[1] - p[1];
                let r = x.hypot(y).max(32.);
                *stick = if x.hypot(y) < 4. {
                    [0.; 2]
                } else {
                    [x / r, y / r]
                };
            }
        }
        if let Some((finger, old)) = &mut self.look {
            if *finger == id {
                let k = 0.011 * sensitivity;
                self.turn[0] += (p[0] - old[0]) * k;
                self.turn[1] += (old[1] - p[1]) * k;
                *old = p;
            }
        }
        for (j, b) in self.buttons.iter_mut().enumerate() {
            if *b == Some(id) && !inside(KEYS[j].1, p) {
                *b = None;
            }
        }
    }
    pub fn up(&mut self, id: i32, p: [f32; 2], d: &mut Drill) -> bool {
        if self.stick.is_some_and(|(i, _)| i == id) {
            self.stick = None;
        }
        if self.look.is_some_and(|(i, _)| i == id) {
            self.look = None;
        }
        let Some(j) = self.buttons.iter().position(|&b| b == Some(id)) else {
            return false;
        };
        self.buttons[j] = None;
        if !inside(KEYS[j].1, p) {
            return false;
        }
        let cmd = match KEYS[j].0 {
            Key::Menu => return true,
            Key::Scan => Command::Scan,
            Key::Next => Command::Next,
            Key::Approach => Command::Approach,
            Key::Home => Command::Home,
            Key::Use => Command::Use,
            _ => return false,
        };
        if d.eva().is_none_or(|e| {
            e.cycle > 0.
                || (cmd == Command::Use && !e.ready())
                || (e.returning && matches!(cmd, Command::Scan | Command::Next | Command::Home))
        }) {
            return false;
        }
        self.signal = Some(match cmd {
            Command::Scan => Signal::Ring,
            Command::Use => Signal::Cargo,
            _ => Signal::Winch,
        });
        d.eva_command(cmd);
        false
    }
    fn held(&self, k: Key) -> bool {
        KEYS.iter()
            .zip(self.buttons)
            .any(|(&(key, _), id)| key == k && id.is_some())
    }
    pub fn take_signal(&mut self) -> Option<Signal> {
        self.signal.take()
    }
    pub fn tick(&mut self, d: &mut Drill, dt: f32, remaining: u32) {
        let [strafe, forward] = self.stick.map_or([0.; 2], |(_, stick)| stick);
        let [yaw, pitch] = self.turn.map(|x| x / remaining.max(1) as f32);
        self.turn[0] -= yaw;
        self.turn[1] -= pitch;
        let lift = u8::from(self.held(Key::Up)) as f32 - u8::from(self.held(Key::Down)) as f32;
        d.eva_step(
            Input {
                strafe,
                forward,
                lift,
                yaw,
                pitch,
                brake: self.held(Key::Brake),
            },
            dt,
        );
        self.burn -= dt;
        if d.eva().is_some_and(|e| e.thrust > 0.2) && self.burn <= 0. {
            self.signal.get_or_insert(Signal::Burn);
            self.burn = 0.59;
        }
    }
    pub fn render(&self, d: &Drill, out: &mut [Color]) {
        let (Some(e), Some(air), Some(out)) = (d.eva(), d.air(), out.get_mut(..WIDTH * HEIGHT))
        else {
            return;
        };
        let mut p = Paint(out);
        let mask = [9, 19, 27, 255];
        let center = |p: &mut Paint<'_>, y: usize, s: &str, c: Color| {
            let w = s.chars().count() * 8;
            p.text(240 - w / 2, y, s, c);
        };
        // Two curved gaskets stay outside the optical centre and the touch controls.
        for i in 0..58 {
            let inset = (58 - i) * (58 - i) / 91;
            for x in [i, WIDTH - i - 1] {
                p.fill(rect(x, 0, 1, inset + 2), mask);
                p.fill(rect(x, HEIGHT - inset - 2, 1, inset + 2), mask);
            }
        }
        for side in [2, 475] {
            for y in (56..166).step_by(9) {
                p.fill(rect(side, y, 3, 1), TEAL);
            }
        }
        if e.pulse > 0. {
            p.ring([240., 108.], (1.65 - e.pulse) * 153., 1.6, TEAL, 135);
        }
        for i in 0..4 {
            if (i == 3) != (e.selected == 3) {
                continue;
            }
            let [x, y, z] = diff(e.target(i), e.position);
            let (s, c) = e.yaw.sin_cos();
            let (u, v) = e.pitch.sin_cos();
            let k = x * s + y * c;
            let depth = k * v + z * u;
            let right = x * c - y * s;
            let up = z * v - k * u;
            let a = 240. + right * 148.65 / depth.max(0.3);
            let b = 108. - up * 148.65 / depth.max(0.3);
            if depth < 0.3 || !(90. ..382.).contains(&a) || !(46. ..147.).contains(&b) {
                if i == e.selected {
                    let edge = if depth < 0.3 || right.abs() > up.abs() * 2.6 {
                        if right > 0. {
                            1
                        } else {
                            -1
                        }
                    } else {
                        0
                    };
                    let cx = 240 + edge * 142;
                    let cy = if edge != 0 {
                        108
                    } else if up > 0. {
                        43
                    } else {
                        140
                    };
                    for r in 0i32..6 {
                        let (x, y) = if edge != 0 {
                            (cx - edge * r, cy)
                        } else {
                            (cx, cy + if up > 0. { r } else { -r })
                        };
                        let (w, h) = if edge != 0 { (0, r) } else { (r, 0) };
                        p.fill(
                            rect(
                                (x - w) as usize,
                                (y - h) as usize,
                                (2 * w + 1) as usize,
                                (2 * h + 1) as usize,
                            ),
                            AMBER,
                        );
                    }
                }
                continue;
            }
            if e.distance(i) < 4. && i == e.selected {
                continue;
            }
            let (x, y) = (a as usize, b as usize);
            let ink = match e.status(i) {
                Status::Green | Status::Home => TEAL,
                Status::Unknown => AMBER,
                _ => RED,
            };
            let r = if i == e.selected { 12 } else { 7 };
            for dx in [x - r, x + r - 4] {
                for dy in [y - r, y + r] {
                    p.fill(rect(dx, dy, 5, 1), ink);
                }
            }
            for dx in [x - r, x + r] {
                for dy in [y - r, y + r - 4] {
                    p.fill(rect(dx, dy, 1, 5), ink);
                }
            }
            p.dim(rect(x - 9, y + r + 1, 18, 10), mask, 210);
            p.text(x - 8, y + r + 2, ["01", "02", "03", "ПТ"][i], ink);
        }
        p.fill(rect(239, 107, 2, 2), WHITE);
        p.dim(rect(86, 6, 303, 30), mask, 218);
        p.fill(rect(86, 6, 3, 30), TEAL);
        let o = if air.left < 26. { RED } else { TEAL };
        p.text(
            96,
            11,
            &format!(
                "O2 {:03}{}",
                air.left.ceil() as u16,
                if air.reserve { "+" } else { "" }
            ),
            o,
        );
        p.fill(rect(96, 24, 66, 3), [48, 63, 70, 255]);
        p.fill(rect(96, 24, (66. * air.left / air.capacity) as usize, 3), o);
        center(&mut p, 11, plan(e.site).title, WHITE);
        center(
            &mut p,
            23,
            if e.returning {
                "ВОЗВРАТ / ПТ-6"
            } else {
                "ВКД / ДЖЕК"
            },
            TEAL,
        );
        p.text(313, 11, &format!("{:3.1} М/С", e.speed()), WHITE);
        p.text(
            313,
            23,
            &format!("ЖИЗНЬ {:03}", d.health()),
            if d.health() < 45 { RED } else { TEAL },
        );
        let (status, ink) = match e.status(e.selected) {
            Status::Green => ("ГЕРМЕТИЧЕН", TEAL),
            Status::Unknown => ("НЕТ ДАННЫХ", AMBER),
            Status::Vacuum => ("РАЗРЫВ", RED),
            Status::Crushed => ("ЗАВАРЕН", RED),
            Status::Home => ("ПОЛСТАВКИ", TEAL),
        };
        let detail = format!(
            "{}   {:02} М   {}",
            ["01", "02", "03", "ПТ"][e.selected],
            e.distance(e.selected).ceil() as u16,
            status
        );
        p.dim(rect(129, 147, 222, 23), mask, 209);
        center(&mut p, 150, &detail, ink);
        let green = (0..3).find(|i| e.status(*i) == Status::Green);
        let advice = if e.blocked {
            "ПРЕГРАДА / ОБОЙДИ"
        } else if e.ready() {
            "НАЖМИ ВХОД"
        } else if e.assist {
            "ПОДЛЁТ / СТИК ОТМЕНЯЕТ"
        } else if matches!(e.status(e.selected), Status::Vacuum | Status::Crushed) {
            match green {
                Some(i) => [
                    "ЦЕЛЬ > 01 / ПОДЛЁТ",
                    "ЦЕЛЬ > 02 / ПОДЛЁТ",
                    "ЦЕЛЬ > 03 / ПОДЛЁТ",
                ][i],
                None if e.distance(e.selected) < 5.8 => "СКАН > НАЙТИ ВХОД",
                _ => "ПОДЛЕТИ И СКАНИРУЙ",
            }
        } else if e.distance(e.selected) < 4. && e.speed() >= 0.86 {
            "СБРОСЬ СКОРОСТЬ"
        } else if e.distance(e.selected) < 4. {
            "ПОДЛЁТ ДЛЯ СТЫКОВКИ"
        } else if e.selected == 3 {
            "ДЕРЖИ КУРС НА ПТ-6"
        } else if e.pulse > 0. {
            "СКАН ДО 10 М"
        } else {
            "ВЫБЕРИ ЦЕЛЬ И ПОДЛЕТИ"
        };

        if e.cycle > 0. {
            let t = (e.cycle / 1.2).clamp(0., 1.);
            p.dim(rect(0, 0, WIDTH, HEIGHT), BLACK, (t * 220.) as u16);
            p.fill(rect(128, 90, 224, 37), mask);
            center(&mut p, 99, "ВЫРАВНИВАНИЕ ДАВЛЕНИЯ", WHITE);
            for i in 0..24 {
                p.fill(
                    rect(145 + i * 8, 115, 6, 4),
                    if (i as f32) < 24. * t {
                        TEAL
                    } else {
                        [44, 69, 80, 255]
                    },
                );
            }
            return;
        }
        center(&mut p, 160, advice, WHITE);
        let [dx, dy] = self.stick.map_or([0.; 2], |(_, v)| v);
        p.ring(PAD, 43., 43., BLACK, 108);
        p.ring(PAD, 43., 1., TEAL, 188);
        p.ring([PAD[0] + dx * 29., PAD[1] - dy * 29.], 11., 11., TEAL, 195);
        p.dim(rect(194, 176, 188, 29), mask, 201);
        p.text(
            201,
            181,
            if e.returning {
                "ГРУЗ ЕЩЁ НЕ СДАН"
            } else {
                "ПОИСК ШЛЮЗА / 3 УЗЛА"
            },
            TEAL,
        );
        p.text(
            201,
            193,
            if e.returning {
                "ДОБЕРИСЬ ДО БУКСИРА"
            } else {
                "ЗЕЛЁНЫЙ > ВХОД"
            },
            WHITE,
        );
        for (k, r) in KEYS {
            if e.returning && matches!(k, Key::Scan | Key::Next | Key::Home) {
                continue;
            }
            let s = match k {
                Key::Menu => "МЕНЮ",
                Key::Up => "ВВЕРХ",
                Key::Down => "ВНИЗ",
                Key::Brake => "ТОРМОЗ",
                Key::Scan => "СКАН",
                Key::Next => "ЦЕЛЬ >",
                Key::Approach if e.assist => "ОТМЕНА",
                Key::Approach => "ПОДЛЁТ",
                Key::Use => "ВХОД",
                Key::Home => "К ПТ-6",
            };
            let ink = if k == Key::Use && !e.ready() {
                [131, 146, 151, 255]
            } else if k == Key::Approach || k == Key::Use {
                AMBER
            } else {
                TEAL
            };
            let down = self.held(k);
            p.dim(r, if down { ink } else { mask }, 220);
            p.fill(rect(r.x, r.y, r.w, 2), ink);
            p.text(
                r.x + (r.w - s.chars().count() * 8) / 2,
                r.y + r.h / 2 - 4,
                s,
                if down { BLACK } else { ink },
            );
        }
    }
}
