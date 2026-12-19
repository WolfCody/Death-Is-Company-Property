// SPDX-License-Identifier: GPL-3.0-or-later
//! Four-finger mobile controls for the isolated game drill. Original Company
//! terminal colors; no Dungeon or Shattered UI assets.
use super::{Color, Rect, AMBER, EDGE, MUTED, RED, TEAL, WHITE};
use font8x8::{UnicodeFonts, BASIC_FONTS};

pub const WIDTH: usize = 480;
pub const HEIGHT: usize = 216;
const LEFT: Rect = super::rect(13, 11, 48, 42);
const RIGHT: Rect = super::rect(67, 11, 48, 42);
const EXIT: Rect = super::rect(241, 11, 60, 39);
const FIRE: Rect = super::rect(411, 11, 56, 56);
const RELOAD: Rect = super::rect(411, 165, 56, 39);
const INSPECT_BACK: Rect = super::rect(399, 11, 68, 39);
const MODEL: Rect = super::rect(330, 165, 73, 39);
const MOVE: Rect = super::rect(12, 112, 112, 94);
const PAD: [f32; 2] = [61.0, 162.0];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Role {
    Move,
    Look,
    Left,
    Right,
    Fire,
    Reload,
    Exit,
    Model,
}

#[derive(Clone, Copy, Debug)]
struct Touch {
    id: i32,
    role: Role,
    point: [f32; 2],
    origin: [f32; 2],
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Input {
    pub forward: f32,
    pub strafe: f32,
    pub look_x: f32,
    pub look_y: f32,
    pub lean: f32,
    pub fire: bool,
    pub reload: bool,
}

#[derive(Default)]
pub struct Controls {
    fingers: [Option<Touch>; 7],
    look: [f32; 2],
    reload: bool,
    exit: bool,
    model: bool,
    shot: bool,
}

fn hit(rect: Rect, [x, y]: [f32; 2]) -> bool {
    x >= rect.x as f32
        && x < (rect.x + rect.w) as f32
        && y >= rect.y as f32
        && y < (rect.y + rect.h) as f32
}
impl Controls {
    pub fn down(&mut self, id: i32, point: [f32; 2]) {
        if self.fingers.iter().flatten().any(|t| t.id == id) {
            return;
        }
        let role = if hit(LEFT, point) {
            Role::Left
        } else if hit(RIGHT, point) {
            Role::Right
        } else if hit(FIRE, point) {
            Role::Fire
        } else if hit(RELOAD, point) {
            Role::Reload
        } else if hit(MODEL, point) {
            Role::Model
        } else if hit(EXIT, point) {
            Role::Exit
        } else if hit(MOVE, point) {
            Role::Move
        } else if (244.0..WIDTH as f32).contains(&point[0])
            && (56.0..HEIGHT as f32).contains(&point[1])
        {
            Role::Look
        } else {
            return;
        };
        if self.held(role) {
            return;
        }
        if let Some(slot) = self.fingers.iter_mut().find(|f| f.is_none()) {
            *slot = Some(Touch {
                id,
                role,
                point,
                origin: point,
            });
            if role == Role::Fire {
                self.shot = true;
            }
        }
    }

    pub fn portrait_down(&mut self, id: i32, point: [f32; 2]) {
        if hit(EXIT, point) {
            self.down(id, point);
        }
    }

    pub fn moved(&mut self, id: i32, point: [f32; 2]) {
        if !point.into_iter().all(f32::is_finite) {
            return;
        }
        if let Some(t) = self.fingers.iter_mut().flatten().find(|t| t.id == id) {
            if t.role == Role::Look {
                self.look[0] = (self.look[0] + (point[0] - t.point[0]).clamp(-120., 120.) * 0.005)
                    .clamp(-0.8, 0.8);
                self.look[1] = (self.look[1] - (point[1] - t.point[1]).clamp(-120., 120.) * 0.005)
                    .clamp(-0.8, 0.8);
            }
            t.point = point;
        }
    }

    pub fn up(&mut self, id: i32, point: [f32; 2]) {
        if let Some(slot) = self
            .fingers
            .iter_mut()
            .find(|f| f.is_some_and(|t| t.id == id))
        {
            if let Some(t) = slot.take() {
                if t.role == Role::Reload && hit(RELOAD, point) {
                    self.reload = true;
                }
                if t.role == Role::Exit && hit(EXIT, point) {
                    self.exit = true;
                }
                if t.role == Role::Model && hit(MODEL, point) {
                    self.model = true;
                }
            }
        }
    }

    pub fn cancel(&mut self) {
        *self = Self::default();
    }
    pub fn take_exit(&mut self) -> bool {
        std::mem::take(&mut self.exit)
    }

    pub fn take_model(&mut self) -> bool {
        std::mem::take(&mut self.model)
    }

    fn held(&self, role: Role) -> bool {
        self.fingers.iter().flatten().any(|t| t.role == role)
    }

    fn stick(&self) -> [f32; 2] {
        let Some(t) = self.fingers.iter().flatten().find(|t| t.role == Role::Move) else {
            return [0.; 2];
        };
        let x = (t.point[0] - t.origin[0]).clamp(-34., 34.);
        let y = (t.point[1] - t.origin[1]).clamp(-34., 34.);
        let length = x.hypot(y);
        if length < 4. {
            return [0.; 2];
        }
        [x / length.max(34.), y / length.max(34.)]
    }

    pub fn take_input(&mut self) -> Input {
        let [strafe, y] = self.stick();
        let [look_x, look_y] = std::mem::take(&mut self.look);
        let fire = std::mem::take(&mut self.shot) || self.held(Role::Fire);
        Input {
            forward: -y,
            strafe,
            look_x,
            look_y,
            lean: f32::from(u8::from(self.held(Role::Right)))
                - f32::from(u8::from(self.held(Role::Left))),
            fire,
            reload: std::mem::take(&mut self.reload),
        }
    }
}

#[derive(Clone, Copy)]
pub struct Readout {
    pub health: u8,
    pub loaded: u16,
    pub reserve: u16,
    pub contacts: u8,
    pub reload_fraction: f32,
}

pub fn overlay(pixels: &mut [Color], controls: &Controls, data: Readout) {
    let Some(pixels) = pixels.get_mut(..WIDTH * HEIGHT) else {
        return;
    };
    let mut hud = Paint(pixels);
    let plate = [13, 19, 22, 255];
    let button = [18, 25, 29, 255];
    hud.dim(super::rect(128, 11, 101, 51), plate, 224);
    hud.fill(super::rect(128, 11, 101, 1), EDGE);
    hud.text(135, 17, "LAB / GT", TEAL);
    hud.text(135, 30, &format!("CNT {:02}", data.contacts), WHITE);
    hud.fill(super::rect(135, 47, 87, 4), EDGE);
    hud.fill(
        super::rect(135, 47, 87 * usize::from(data.health.min(100)) / 100, 4),
        if data.health <= 30 { RED } else { TEAL },
    );
    hud.dim(super::rect(308, 11, 95, 49), plate, 224);
    hud.fill(super::rect(308, 11, 95, 1), EDGE);
    hud.text(315, 17, "AMMO", MUTED);
    hud.text(
        315,
        32,
        &format!("{:02}/{:03}", data.loaded.min(99), data.reserve.min(999)),
        if data.loaded == 0 { RED } else { WHITE },
    );
    if data.reload_fraction > 0. {
        let width = (80.0 * data.reload_fraction.clamp(0., 1.)) as usize;
        hud.fill(super::rect(315, 49, width, 3), AMBER);
    }
    for (r, role, label, accent) in [
        (LEFT, Role::Left, "< L", TEAL),
        (RIGHT, Role::Right, "R >", TEAL),
        (FIRE, Role::Fire, "FIRE", AMBER),
        (RELOAD, Role::Reload, "LOAD", WHITE),
        (EXIT, Role::Exit, "EXIT", MUTED),
        (MODEL, Role::Model, "DZEK", TEAL),
    ] {
        let down = controls.held(role);
        hud.dim(
            r,
            if down { accent } else { button },
            if down { 216 } else { 184 },
        );
        hud.fill(super::rect(r.x, r.y, r.w, 1), accent);
        hud.fill(super::rect(r.x, r.y + r.h - 1, r.w, 1), EDGE);
        hud.text(
            r.x + (r.w - label.len() * 8) / 2,
            r.y + (r.h - 8) / 2,
            label,
            if down { plate } else { accent },
        );
    }
    hud.ring(PAD, 35., 1.3, TEAL, 150);
    let [x, y] = controls.stick();
    hud.ring([PAD[0] + x * 22., PAD[1] + y * 22.], 9., 9., TEAL, 190);
    for (x, y, w, h) in [
        (231, 107, 5, 1),
        (244, 107, 5, 1),
        (240, 99, 1, 5),
        (240, 112, 1, 5),
    ] {
        hud.fill(super::rect(x, y, w, h), WHITE);
    }
}

struct Paint<'a>(&'a mut [Color]);
impl Paint<'_> {
    fn fill(&mut self, r: Rect, c: Color) {
        self.dim(r, c, 255);
    }
    fn dim(&mut self, r: Rect, c: Color, a: u16) {
        for y in r.y..(r.y + r.h).min(HEIGHT) {
            for x in r.x..(r.x + r.w).min(WIDTH) {
                let p = &mut self.0[y * WIDTH + x];
                for i in 0..3 {
                    p[i] = ((u16::from(p[i]) * (255 - a) + u16::from(c[i]) * a) / 255) as u8;
                }
            }
        }
    }
    fn text(&mut self, x: usize, y: usize, s: &str, c: Color) {
        for (i, ch) in s.chars().enumerate() {
            if let Some(g) = BASIC_FONTS.get(ch) {
                for (row, bits) in g.into_iter().enumerate() {
                    for k in 0..8 {
                        if bits & (1 << k) != 0 {
                            self.fill(super::rect(x + i * 8 + k, y + row, 1, 1), c);
                        }
                    }
                }
            }
        }
    }
    fn ring(&mut self, [cx, cy]: [f32; 2], r: f32, w: f32, c: Color, a: u16) {
        for y in (cy - r).max(0.) as usize..(cy + r + 1.) as usize {
            for x in (cx - r).max(0.) as usize..(cx + r + 1.) as usize {
                let d = (x as f32 - cx).powi(2) + (y as f32 - cy).powi(2);
                if d <= r * r && d >= (r - w) * (r - w) {
                    self.dim(super::rect(x, y, 1, 1), c, a);
                }
            }
        }
    }
}

pub fn rotate_notice(pixels: &mut [Color]) {
    let Some(pixels) = pixels.get_mut(..WIDTH * HEIGHT) else {
        return;
    };
    pixels.fill([11, 14, 16, 255]);
    let mut h = Paint(pixels);
    h.fill(super::rect(108, 78, 264, 1), TEAL);
    h.text(140, 93, "TURN PHONE SIDEWAYS", WHITE);
    h.text(148, 115, "GUNTEST IS PAUSED", MUTED);
    h.dim(EXIT, [18, 25, 29, 255], 255);
    h.fill(super::rect(EXIT.x, EXIT.y, EXIT.w, 1), EDGE);
    h.text(EXIT.x + 14, EXIT.y + 15, "EXIT", MUTED);
}

/// Operator inspection is a terminal display, not a simulation camera.
pub struct Inspector {
    pub yaw: f32,
    touch: Option<(i32, f32, bool)>,
}
impl Default for Inspector {
    fn default() -> Self {
        Self {
            yaw: -0.22,
            touch: None,
        }
    }
}
impl Inspector {
    pub fn down(&mut self, id: i32, p: [f32; 2]) {
        if self.touch.is_none()
            && (0.0..WIDTH as f32).contains(&p[0])
            && (0.0..HEIGHT as f32).contains(&p[1])
        {
            self.touch = Some((id, p[0], hit(INSPECT_BACK, p)));
        }
    }
    pub fn moved(&mut self, id: i32, p: [f32; 2]) {
        if let Some((owner, x, back)) = &mut self.touch {
            if *owner == id && !*back && p[0].is_finite() {
                self.yaw = (self.yaw + (p[0] - *x).clamp(-120., 120.) * 0.013)
                    .rem_euclid(std::f32::consts::TAU);
                *x = p[0];
            }
        }
    }
    pub fn up(&mut self, id: i32, p: [f32; 2]) -> bool {
        if self.touch.is_some_and(|t| t.0 == id) {
            return self
                .touch
                .take()
                .is_some_and(|t| t.2 && hit(INSPECT_BACK, p));
        }
        false
    }
    pub fn cancel(&mut self) {
        self.touch = None;
    }
}

pub fn inspection_overlay(pixels: &mut [Color], loaded: bool) {
    let Some(pixels) = pixels.get_mut(..WIDTH * HEIGHT) else {
        return;
    };
    let mut h = Paint(pixels);
    h.dim(super::rect(12, 11, 207, 39), [13, 19, 22, 255], 225);
    h.text(20, 18, "CREW ASSET  //  DZEK", TEAL);
    h.text(20, 32, "MODEL INSPECTION", WHITE);
    h.dim(INSPECT_BACK, [13, 19, 22, 255], 235);
    h.fill(
        super::rect(INSPECT_BACK.x, INSPECT_BACK.y, INSPECT_BACK.w, 1),
        AMBER,
    );
    h.text(INSPECT_BACK.x + 18, INSPECT_BACK.y + 15, "BACK", WHITE);
    h.text(
        14,
        193,
        if loaded {
            "SWIPE TO ROTATE"
        } else {
            "MODEL UNAVAILABLE"
        },
        if loaded { MUTED } else { RED },
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn portrait_gate_only_captures_the_visible_exit() {
        let mut h = Controls::default();
        h.portrait_down(1, [430., 28.]);
        h.up(1, [430., 28.]);
        assert!(!h.take_input().fire);
        h.portrait_down(1, [340., 175.]);
        h.up(1, [340., 175.]);
        assert!(!h.take_model());
        h.portrait_down(1, [270., 29.]);
        h.up(1, [270., 29.]);
        assert!(h.take_exit());
    }

    #[test]
    fn inspector_capture_rotates_without_triggering_back_or_leaking_input() {
        let mut h = Controls::default();
        h.down(6, [350., 180.]);
        h.up(6, [350., 180.]);
        assert!(h.take_model());
        assert!(!h.take_model());
        let mut i = Inspector::default();
        let a = i.yaw;
        i.down(4, [200., 100.]);
        i.moved(4, [240., 100.]);
        assert_ne!(i.yaw, a);
        assert!(!i.up(4, [432., 32.]));
        i.down(5, [432., 32.]);
        i.cancel();
        assert!(!i.up(5, [432., 32.]));
        i.down(5, [432., 32.]);
        assert!(i.up(5, [432., 32.]));
    }
    #[test]
    fn four_fingers_capture_and_input_does_not_stick() {
        let mut h = Controls::default();
        h.down(1, [40., 163.]);
        h.moved(1, [60., 134.]);
        h.down(2, [300., 100.]);
        h.moved(2, [320., 90.]);
        h.down(3, [30., 22.]);
        h.down(4, [429., 30.]);
        let i = h.take_input();
        assert!(
            i.forward > 0.
                && i.strafe > 0.
                && i.look_x > 0.
                && i.look_y > 0.
                && i.lean == -1.
                && i.fire
        );
        assert_eq!(h.take_input().look_x, 0.);
        h.up(3, [200., 200.]);
        assert_eq!(h.take_input().lean, 0.);
        h.cancel();
        let i = h.take_input();
        assert!(!i.fire && i.forward == 0. && i.strafe == 0.);
    }
    #[test]
    fn tap_edges_are_delivered_once_and_release_outside_does_not_reload() {
        let mut h = Controls::default();
        h.down(0, [431., 180.]);
        h.up(0, [100., 150.]);
        assert!(!h.take_input().reload);
        h.down(0, [431., 180.]);
        h.up(0, [431., 180.]);
        assert!(h.take_input().reload);
        assert!(!h.take_input().reload);
        h.down(0, [429., 30.]);
        h.up(0, [429., 30.]);
        assert!(h.take_input().fire);
        assert!(!h.take_input().fire);
    }
}
