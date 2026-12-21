// SPDX-License-Identifier: GPL-3.0-or-later
//! Four-finger mobile controls for the isolated game drill. Original Company
//! terminal colors; no Dungeon or Shattered UI assets.
use super::lettering::glyph;
use super::{Color, Rect, AMBER, EDGE, MUTED, RED, TEAL, WHITE};
use company_game::drill::shift::{Supply, ARMS};
use wolf_engine::trauma::MED_FIELDS;

pub const WIDTH: usize = 480;
pub const HEIGHT: usize = 216;
// Dungeon GuNTest takes physical screen pixels, not the internal HUD grid.
pub(super) const LOOK_RADIANS_PER_PIXEL: f32 = 0.004;
const LEFT: Rect = super::rect(87, 14, 36, 38);
const RIGHT: Rect = super::rect(126, 14, 36, 38);
const EXIT: Rect = super::rect(359, 187, 50, 25);
const FIRE: Rect = super::rect(415, 8, 54, 54);
const ADS: Rect = super::rect(347, 101, 65, 35);
const LIGHT: Rect = super::rect(423, 70, 49, 27);
const PHOTO: Rect = super::rect(216, 189, 48, 25);
const RELOAD: Rect = super::rect(365, 6, 46, 29);
const INSPECT_BACK: Rect = super::rect(399, 11, 68, 39);
const MODEL: Rect = super::rect(365, 39, 46, 26);
const JUMP: Rect = super::rect(30, 8, 54, 54);
const CANCEL_CARE: Rect = super::rect(137, 127, 206, 22);
const MED: Rect = super::rect(108, 185, 34, 27);
const APPLY: Rect = super::rect(315, 147, 78, 25);
const STOP: Rect = super::rect(315, 188, 78, 19);
const CLOSE_MED: Rect = super::rect(399, 11, 68, 39);
const PARTS: [&str; 7] = ["HEAD", "CHEST", "CORE", "L ARM", "R ARM", "L LEG", "R LEG"];
const KITS: [&str; wolf_engine::trauma::KITS] =
    ["WRAP", "SPLINT", "RELIEF", "EPINEPHRINE", "TRANEXAMIC ACID"];
const STOCK_FIELDS: [usize; KITS.len()] = [28, 29, 30, 41, 42];
fn part_box(part: usize) -> Rect {
    super::rect(14, 29 + 24 * part, 150, 22)
}
fn kit_box(kit: usize) -> Rect {
    super::rect(305, 62 + 17 * kit, 132, 16)
}
const MOVE: Rect = super::rect(12, 112, 112, 94);
const PAD: [f32; 2] = [61.0, 162.0];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Role {
    Supply(Supply),
    Move,
    Look,
    Left,
    Right,
    Fire,
    Ads,
    Light,
    Photo,
    Reload,
    Exit,
    Model,
    Med,
    CancelCare,
    Jump,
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
    /// Yaw change in radians, before applying the look preference or ADS.
    pub look_x: f32,
    /// Pitch change in radians; swiping upward is positive.
    pub look_y: f32,
    pub lean: f32,
    pub fire: bool,
    pub ads: bool,
    pub light: bool,
    pub reload: bool,
    pub treatment: i32,
    pub jump: bool,
    pub sprint: bool,
}

#[derive(Default)]
pub struct Controls {
    four: bool,
    aim_ticks: u8,
    order: Option<Supply>,
    fingers: [Option<Touch>; 7],
    look: [f32; 2],
    look_scale: Option<f32>,
    reload: bool,
    exit: bool,
    model: bool,
    shot: bool,
    capture: bool,
    capture_notice: Option<(bool, std::time::Instant)>,
    ads: bool,
    light: bool,
    med_open: bool,
    jump: bool,
    med_touch: Option<(i32, [f32; 2])>,
    part: usize,
    kit: usize,
    treatment: i32,
    treating: bool,
    priority: usize,
}

fn hit(rect: Rect, [x, y]: [f32; 2]) -> bool {
    x >= rect.x as f32
        && x < (rect.x + rect.w) as f32
        && y >= rect.y as f32
        && y < (rect.y + rect.h) as f32
}
fn supply_slot(item: Supply) -> Rect {
    if let Some((kit, _)) = item.medical_pack() {
        super::rect(130 + kit * 43, 123, 42, 25)
    } else {
        super::rect(130 + item as usize * 53, 150, 51, 25)
    }
}
impl Controls {
    pub fn set_four(&mut self, four: bool) {
        if self.four != four {
            self.cancel();
            self.four = four;
        }
    }
    fn layout(&self) -> [Rect; 3] {
        if self.four {
            [
                super::rect(13, 7, 68, 55),
                super::rect(413, 6, 62, 62),
                super::rect(421, 103, 50, 47),
            ]
        } else {
            [ADS, FIRE, JUMP]
        }
    }
    fn aim_slide(&self) -> f32 {
        if !self.four {
            return 0.;
        }
        self.fingers
            .iter()
            .flatten()
            .find(|t| t.role == Role::Ads)
            .map_or(0., |t| {
                let dx = t.point[0] - t.origin[0];
                dx.signum() * ((dx.abs() - 8.) / 14.).clamp(0., 1.)
            })
    }

    pub fn take_order(&mut self) -> Option<Supply> {
        self.order.take()
    }
    pub fn dock_down(&mut self, id: i32, point: [f32; 2]) {
        self.press(id, point, true);
    }
    pub fn down(&mut self, id: i32, point: [f32; 2]) {
        self.press(id, point, false);
    }
    fn press(&mut self, id: i32, point: [f32; 2], dock: bool) {
        if self.med_open {
            if point.iter().all(|v| v.is_finite()) && self.med_touch.is_none() {
                self.med_touch = Some((id, point));
            }
            return;
        }
        if self.fingers.iter().flatten().any(|t| t.id == id) {
            return;
        }
        let [aim, fire, jump] = self.layout();
        let role = if let Some(item) = Supply::ALL
            .into_iter()
            .find(|&item| dock && !self.treating && hit(supply_slot(item), point))
        {
            Role::Supply(item)
        } else if hit(LEFT, point) {
            Role::Left
        } else if hit(RIGHT, point) {
            Role::Right
        } else if hit(fire, point) {
            Role::Fire
        } else if hit(aim, point) {
            Role::Ads
        } else if hit(LIGHT, point) {
            Role::Light
        } else if hit(PHOTO, point) {
            Role::Photo
        } else if hit(RELOAD, point) {
            Role::Reload
        } else if hit(jump, point) {
            Role::Jump
        } else if self.treating && hit(CANCEL_CARE, point) {
            Role::CancelCare
        } else if hit(MED, point) {
            Role::Med
        } else if hit(MODEL, point) {
            Role::Model
        } else if hit(EXIT, point) {
            Role::Exit
        } else if hit(MOVE, point) {
            Role::Move
        } else if ((if self.four { 205. } else { 244. })..WIDTH as f32).contains(&point[0])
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
            if role == Role::Ads {
                self.aim_ticks = 0;
            }
            if role == Role::Fire {
                self.shot = true;
            }
        }
    }

    pub fn portrait_down(&mut self, id: i32, point: [f32; 2]) {
        if hit(EXIT, point) {
            if self.med_open {
                self.cancel();
            }
            self.down(id, point);
        }
    }

    /// Set physical framebuffer pixels per logical HUD unit. Touch hit tests
    /// remain in the existing logical coordinate system.
    pub fn set_look_scale(&mut self, viewport_scale: f32) {
        self.look_scale =
            (viewport_scale.is_finite() && viewport_scale > 0.).then_some(viewport_scale);
    }

    pub fn moved(&mut self, id: i32, point: [f32; 2]) {
        if !point.into_iter().all(f32::is_finite) {
            return;
        }
        if let Some(t) = self.fingers.iter_mut().flatten().find(|t| t.id == id) {
            if t.role == Role::Look {
                let radians = self.look_scale.unwrap_or(1.) * LOOK_RADIANS_PER_PIXEL;
                let next = [
                    self.look[0] + (point[0] - t.point[0]) * radians,
                    self.look[1] - (point[1] - t.point[1]) * radians,
                ];
                if next.into_iter().all(f32::is_finite) {
                    self.look = next;
                }
            }
            t.point = point;
        }
    }

    pub fn up(&mut self, id: i32, point: [f32; 2]) {
        let [aim, _, jump] = self.layout(); // Android can coalesce moves; include the release sample once.
        if self
            .fingers
            .iter()
            .flatten()
            .any(|t| t.id == id && t.role == Role::Look)
        {
            self.moved(id, point);
        }
        if self.med_open {
            if self.med_touch.is_some_and(|(finger, _)| finger == id) {
                let (_, start) = self.med_touch.take().unwrap_or((id, point));
                let tapped = |r| hit(r, start) && hit(r, point);
                if tapped(CLOSE_MED) {
                    self.med_open = false;
                } else if tapped(APPLY) {
                    self.treatment = 1 + (self.kit * PARTS.len() + self.part) as i32;
                } else if tapped(STOP) {
                    self.treatment = -1;
                } else if let Some(part) = (0..PARTS.len()).find(|&i| tapped(part_box(i))) {
                    self.part = part;
                } else if let Some(kit) = (0..KITS.len()).find(|&i| tapped(kit_box(i))) {
                    self.kit = kit;
                }
            }
            return;
        }
        if let Some(slot) = self
            .fingers
            .iter_mut()
            .find(|f| f.is_some_and(|t| t.id == id))
        {
            if let Some(t) = slot.take() {
                if let Role::Supply(item) = t.role {
                    if hit(supply_slot(item), point)
                        && (point[0] - t.origin[0]).hypot(point[1] - t.origin[1]) < 9.
                    {
                        self.order = Some(item);
                    }
                }
                if t.role == Role::Ads {
                    let tap = !self.four
                        || (self.aim_ticks < 22
                            && (point[0] - t.origin[0]).hypot(point[1] - t.origin[1]) < 9.);
                    if tap && hit(aim, point) {
                        self.ads = !self.ads;
                    } else if self.four {
                        self.ads = false;
                    }
                }
                if t.role == Role::Light && hit(LIGHT, point) {
                    self.light = !self.light;
                }
                if t.role == Role::Photo && hit(PHOTO, point) {
                    self.capture = true;
                    self.capture_notice = None;
                }
                if t.role == Role::Reload && hit(RELOAD, point) {
                    self.reload = true;
                }
                if t.role == Role::Exit && hit(EXIT, point) {
                    self.exit = true;
                }
                if t.role == Role::Jump && hit(jump, point) {
                    self.jump = true;
                }
                if t.role == Role::Med && hit(MED, point) {
                    self.fingers.fill(None);
                    self.look = [0.; 2];
                    self.shot = false;
                    self.jump = false;
                    self.reload = false;
                    self.med_open = true;
                    self.part = self.priority;
                }
                if t.role == Role::CancelCare && hit(CANCEL_CARE, point) {
                    self.treatment = -1;
                }
                if t.role == Role::Model && hit(MODEL, point) {
                    self.model = true;
                }
            }
        }
    }

    pub fn sync_medical(&mut self, telemetry: &[f32; MED_FIELDS], began_treatment: bool) {
        self.treating = telemetry[31] >= 0.;
        self.priority = (telemetry[35] as usize).min(6);
        if telemetry[36] <= 0. {
            if let Some(part) = (0..7).find(|&i| telemetry[14 + i] > 0.) {
                self.priority = part;
            }
        }
        if began_treatment && self.treating {
            self.med_open = false;
            self.med_touch = None;
        }
    }

    pub fn presentation_flags(&self) -> (bool, bool, bool) {
        (self.light, self.ads, self.med_open)
    }

    pub fn close_med(&mut self) {
        if self.med_open {
            self.cancel();
        }
    }

    pub fn cancel(&mut self) {
        *self = Self {
            four: self.four,
            ..Self::default()
        };
    }
    pub fn take_exit(&mut self) -> bool {
        std::mem::take(&mut self.exit)
    }

    pub fn take_capture(&mut self) -> bool {
        std::mem::take(&mut self.capture)
    }

    pub fn capture_feedback(&mut self, success: bool) {
        self.capture_notice = Some((success, std::time::Instant::now()));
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
        self.take_step(1)
    }
    /// Distribute physical drag over outstanding 120 Hz ticks, retaining
    /// the exact remainder. Tap edges are still consumed once per batch.
    pub fn take_step(&mut self, remaining: u32) -> Input {
        let treatment = std::mem::take(&mut self.treatment);
        if self.med_open {
            return Input {
                treatment,
                light: self.light,
                ..Input::default()
            };
        }
        let hold = self.four && self.held(Role::Ads);
        if hold {
            self.aim_ticks = self.aim_ticks.saturating_add(1);
            if self.aim_slide() != 0. {
                self.aim_ticks = 22;
            }
        }
        let ads = hold || self.ads;
        let [strafe, y] = self.stick();
        let [look_x, look_y] = self.look.map(|v| v / remaining.max(1) as f32);
        self.look[0] -= look_x;
        self.look[1] -= look_y;
        let fire = std::mem::take(&mut self.shot) || self.held(Role::Fire);
        Input {
            forward: -y,
            strafe,
            look_x,
            look_y,
            lean: (self.aim_slide() + f32::from(u8::from(self.held(Role::Right)))
                - f32::from(u8::from(self.held(Role::Left))))
            .clamp(-1., 1.),
            fire,
            ads,
            light: self.light,
            reload: std::mem::take(&mut self.reload),
            treatment,
            jump: std::mem::take(&mut self.jump),
            sprint: y < -0.87 && !(self.four && ads),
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
    overlay_live(
        pixels,
        controls,
        data,
        Report {
            sight: f32::from(controls.ads),
            ..Report::default()
        },
    );
}

fn overlay_live(pixels: &mut [Color], controls: &Controls, data: Readout, report: Report) {
    let Some(pixels) = pixels.get_mut(..WIDTH * HEIGHT) else {
        return;
    };
    let mut hud = Paint(pixels);
    let plate = [13, 19, 22, 255];
    let button = [18, 25, 29, 255];
    hud.dim(super::rect(179, 16, 162, 33), plate, 149);
    hud.dim(super::rect(179, 16, 162, 1), TEAL, 130);
    hud.dim(super::rect(239, 18, 1, 28), TEAL, 105);
    hud.text(185, 20, "AMMO", MUTED);
    hud.text(
        185,
        32,
        &if data.reserve == u16::MAX {
            format!("{:02}/INF", data.loaded.min(99))
        } else {
            format!("{:02}/{:03}", data.loaded.min(99), data.reserve.min(999))
        },
        if data.loaded == 0 { RED } else { AMBER },
    );
    hud.text(
        246,
        20,
        &format!("CNT {} / K{}", data.contacts, report.kills),
        WHITE,
    );
    if let Some((distance, hp)) = report.nearest {
        hud.text(246, 32, &format!("{distance:.1}M / {hp}"), MUTED);
    }
    hud.fill(
        super::rect(181, 46, 156 * usize::from(data.health.min(100)) / 100, 2),
        if data.health < 35 { RED } else { TEAL },
    );
    if data.reload_fraction > 0. {
        let width = (51.0 * data.reload_fraction.clamp(0., 1.)) as usize;
        hud.fill(super::rect(185, 42, width, 2), AMBER);
    }
    let [aim, fire, jump] = controls.layout();
    for (r, role, label, accent) in [
        (LEFT, Role::Left, "<", TEAL),
        (RIGHT, Role::Right, ">", TEAL),
        (fire, Role::Fire, "FIRE", AMBER),
        (RELOAD, Role::Reload, "LOAD", WHITE),
        (
            aim,
            Role::Ads,
            if controls.four { "< AIM >" } else { "AIM" },
            TEAL,
        ),
        (LIGHT, Role::Light, "LIGHT", AMBER),
        (EXIT, Role::Exit, "MENU", MUTED),
        (MODEL, Role::Model, "DZEK", TEAL),
        (jump, Role::Jump, "JUMP", TEAL),
    ] {
        let active = role == Role::Ads && controls.ads || role == Role::Light && controls.light;
        let down = controls.held(role) || active;
        if matches!(
            role,
            Role::Jump | Role::Left | Role::Right | Role::Fire | Role::Reload
        ) {
            let center = [(r.x + r.w / 2) as f32, (r.y + r.h / 2) as f32];
            let radius = (r.w.min(r.h) / 2) as f32;
            hud.ring(
                center,
                radius,
                radius,
                if down { accent } else { button },
                if down { 153 } else { 84 },
            );
            hud.ring(center, radius, 1.2, accent, if down { 215 } else { 126 });
        } else {
            hud.dim(
                r,
                if down { accent } else { button },
                if down { 168 } else { 92 },
            );
            hud.dim(
                super::rect(r.x, r.y + r.h - 1, r.w, 1),
                accent,
                if down { 240 } else { 105 },
            );
        }
        if matches!(role, Role::Left | Role::Right) {
            hud.text(
                r.x + r.w / 2 - 4,
                r.y + 8,
                label,
                if down { plate } else { accent },
            );
            hud.text(
                r.x + (r.w - 32) / 2,
                r.y + 22,
                "LEAN",
                if down { plate } else { accent },
            );
            continue;
        }
        if role == Role::Ads && controls.four {
            let ink = if down { plate } else { accent };
            hud.text(r.x + 6, r.y + 17, label, ink);
            let cx = (r.x + r.w / 2) as f32;
            hud.dim(super::rect(r.x + 11, r.y + 35, r.w - 22, 2), ink, 150);
            hud.ring(
                [cx + controls.aim_slide() * 21., (r.y + 36) as f32],
                4.,
                4.,
                ink,
                255,
            );
            continue;
        }
        if role == Role::Ads {
            let [cx, cy] = [(r.x + 12) as f32, (r.y + r.h / 2) as f32];
            hud.ring([cx, cy], 6., 1.2, if down { plate } else { accent }, 255);
            hud.fill(
                super::rect(cx as usize - 1, cy as usize - 1, 2, 2),
                if down { plate } else { accent },
            );
            hud.text(
                r.x + 24,
                r.y + (r.h - 8) / 2,
                "AIM",
                if down { plate } else { accent },
            );
            continue;
        }
        hud.text(
            r.x + (r.w - label.len() * 8) / 2,
            r.y + (r.h - 8) / 2,
            label,
            if down { plate } else { accent },
        );
    }
    let photo = controls.held(Role::Photo);
    let mx = PHOTO.x + PHOTO.w / 2;
    let my = PHOTO.y + PHOTO.h / 2;
    hud.dim(PHOTO, button, if photo { 168 } else { 92 });
    hud.dim(
        super::rect(PHOTO.x, PHOTO.y + PHOTO.h - 1, PHOTO.w, 1),
        TEAL,
        130,
    );
    hud.fill(super::rect(mx - 10, my - 6, 20, 13), TEAL);
    hud.fill(super::rect(mx - 4, my - 9, 8, 3), TEAL);
    hud.fill(super::rect(mx - 8, my - 4, 16, 9), plate);
    hud.ring([mx as f32, my as f32 + 0.5], 4., 1.4, WHITE, 255);
    if let Some((ok, when)) = controls.capture_notice {
        if when.elapsed().as_secs_f32() < 2.2 {
            let (msg, accent) = if ok {
                ("PHOTO SAVED", TEAL)
            } else {
                ("PHOTO FAILED", RED)
            };
            hud.dim(super::rect(308, 115, 106, 18), plate, 196);
            hud.text(312, 120, msg, accent);
        }
    }
    hud.ring(PAD, 35., 1.3, TEAL, 150);
    let [x, y] = controls.stick();
    hud.ring([PAD[0] + x * 22., PAD[1] + y * 22.], 9., 9., TEAL, 190);
    if report.sight < 0.89 {
        for (x, y, w, h) in [
            (231usize, 107usize, 5, 1),
            (244, 107, 5, 1),
            (240, 99, 1, 5),
            (240, 112, 1, 5),
        ] {
            let [dx, dy] = report
                .aim
                .map(|d| (d.clamp(-0.1, 0.1) * 148.65).round() as isize);
            hud.fill(
                super::rect(x.wrapping_add_signed(dx), y.wrapping_add_signed(-dy), w, h),
                WHITE,
            );
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Report {
    pub salvage: bool,
    pub reports: u32,
    pub complete: bool,
    pub failed: bool,
    pub seconds: f32,
    pub kills: u8,
    pub overheated: bool,
    pub jammed: bool,
    pub care_interrupted: bool,
    pub sight: f32,
    pub aim: [f32; 2],
    pub nearest: Option<(f32, u16)>,
}

pub fn overlay_trauma(
    pixels: &mut [Color],
    controls: &Controls,
    readout: Readout,
    telemetry: &[f32; MED_FIELDS],
    monitor: &[f32; 4],
    report: Report,
) {
    let Some(pixels) = pixels.get_mut(..WIDTH * HEIGHT) else {
        return;
    };
    let panel = [13, 19, 22, 255];
    if !report.failed {
        let mut p = Paint(pixels);
        let beat = (1. - monitor[1] * 6.).max(0.);
        let red =
            (telemetry[34] * 0.44 + telemetry[25] * 0.001 + monitor[2] * (0.14 + beat * 0.19))
                .clamp(0., 0.58);
        for i in 0..8 {
            let shade = ((monitor[2] * (0.38 - 0.04 * i as f32)).clamp(0., 1.) * 255.) as u16;
            if shade > 0 {
                p.dim(super::rect(0, i * 2, WIDTH, 2), [5, 6, 7, 255], shade);
                p.dim(
                    super::rect(0, HEIGHT - (i + 1) * 2, WIDTH, 2),
                    [5, 6, 7, 255],
                    shade,
                );
            }
        }
        for i in 0..5 {
            let a = (red * (1. - 0.18 * i as f32) * 255.) as u16;
            let ink = [151, 29, 32, 255];
            let q = i * 2;
            if a > 0 {
                p.dim(super::rect(q, q, WIDTH - 2 * q, 2), ink, a);
                p.dim(super::rect(q, HEIGHT - q - 2, WIDTH - 2 * q, 2), ink, a);
                p.dim(super::rect(q, q + 2, 2, HEIGHT - 2 * q - 4), ink, a);
                p.dim(
                    super::rect(WIDTH - q - 2, q + 2, 2, HEIGHT - 2 * q - 4),
                    ink,
                    a,
                );
            }
        }
    }
    if !controls.med_open || report.failed || report.complete {
        overlay_live(pixels, controls, readout, report);
        let mut p = Paint(pixels);
        if !report.failed && !report.complete {
            let accent = if telemetry[36] > 0. { RED } else { TEAL };
            p.dim(MED, panel, if controls.held(Role::Med) { 190 } else { 92 });
            p.text(
                MED.x + (MED.w - 24) / 2,
                MED.y + (MED.h - 8) / 2,
                "MED",
                accent,
            );
        }
        let msg = if report.failed {
            Some(("OPERATOR DOWN", RED))
        } else if report.complete {
            Some(("SECTOR CLEAR", TEAL))
        } else if telemetry[31] >= 0. {
            Some(("CARE / TAP TO STOP", AMBER))
        } else if report.care_interrupted {
            Some(("CARE INTERRUPTED", RED))
        } else if report.jammed {
            Some(("JAM / TAP LOAD", AMBER))
        } else if report.overheated {
            Some(("COOLING", AMBER))
        } else if telemetry[34] > 0.4 && telemetry[45] > 0. {
            Some((
                match telemetry[45] as u8 {
                    1 => "HELMET HIT",
                    2 => "FRONT PLATE HIT",
                    _ => "BACK PLATE HIT",
                },
                AMBER,
            ))
        } else if telemetry[36] > 0. {
            Some(("WOUNDED / MED", RED))
        } else if monitor[3] > 0.5 {
            Some(("WINDED / WALK", AMBER))
        } else if !report.salvage && report.seconds < 5. {
            Some(("CLEAR THE SECTOR", TEAL))
        } else {
            None
        };
        let summary = format!(
            "{:03}s  LEFT {:02}  K {:02}",
            report.seconds.clamp(0., 999.) as u32,
            readout.contacts.min(99),
            report.kills.min(99)
        );
        p.dim(super::rect(150, 176, 180, 10), panel, 82);
        p.text(240 - summary.len() * 4, 177, &summary, WHITE);
        if let Some((label, color)) = msg {
            if telemetry[31] >= 0. {
                p.dim(CANCEL_CARE, panel, 180);
                p.text(240 - label.len() * 4, 134, label, color);
                p.fill(super::rect(137, 147, bar(206, telemetry[33]), 2), AMBER);
            } else {
                let y = if report.complete || report.failed {
                    64
                } else {
                    163
                };
                let w = label.len() * 8;
                p.dim(super::rect(235 - w / 2, y - 1, w + 10, 10), panel, 86);
                p.text(240 - w / 2, y, label, color);
            }
        }
        return;
    }
    let mut p = Paint(pixels);
    p.dim(super::rect(6, 5, 468, 204), panel, 242);
    p.text(14, 13, "MED / BODY", TEAL);
    p.text(173, 13, "LIVE TRIAGE", TEAL);
    p.panel_button(CLOSE_MED, "CLOSE", TEAL, false);
    for (i, label) in PARTS.into_iter().enumerate() {
        let r = part_box(i);
        let injured = telemetry[7 + i] > 0. || telemetry[14 + i] > 0.;
        p.dim(r, if controls.part == i { EDGE } else { panel }, 255);
        p.text(r.x + 5, r.y + 4, label, if injured { RED } else { WHITE });
        p.text(
            r.x + 67,
            r.y + 4,
            if telemetry[14 + i] > 0. { "FRAC" } else { "" },
            AMBER,
        );
        p.text(
            r.x + 109,
            r.y + 4,
            if telemetry[7 + i] > 0. { "BLEED" } else { "" },
            RED,
        );
        p.fill(super::rect(r.x + 5, r.y + 16, 140, 2), MUTED);
        p.fill(
            super::rect(r.x + 5, r.y + 16, bar(140, telemetry[i]), 2),
            if injured { RED } else { TEAL },
        );
    }
    for (i, (label, value)) in [
        ("BLOOD", telemetry[23]),
        ("PAIN", telemetry[24]),
        ("SHOCK", telemetry[25]),
        ("BREATH", telemetry[26]),
        ("HELMET", telemetry[21] * 100.),
        ("FRONT", telemetry[22] * 100.),
        ("BACK", telemetry[40] * 100.),
    ]
    .into_iter()
    .enumerate()
    {
        p.text(
            173,
            35 + i * 17,
            &format!("{label:6} {:3}", value.round().clamp(0., 999.) as u16),
            WHITE,
        );
    }
    if telemetry[43] > 0. {
        p.text(
            173,
            153,
            &format!("EPI {:02}S", telemetry[43].ceil() as u8),
            AMBER,
        );
    }
    if telemetry[44] > 0. {
        p.text(
            173,
            177,
            &format!("TXA {:02}S", telemetry[44].ceil() as u8),
            TEAL,
        );
    }
    if telemetry[31] >= 0. {
        p.fill(super::rect(173, 188, 123, 3), MUTED);
        p.fill(super::rect(173, 188, bar(123, telemetry[33]), 3), AMBER);
    }
    p.text(
        173,
        194,
        &format!("BPM {:3}", monitor[0].round().clamp(0., 999.) as u16),
        if monitor[2] > 0.5 || monitor[3] > 0.5 {
            AMBER
        } else {
            TEAL
        },
    );
    // Short, colored tick rather than a high-contrast full-panel flash.
    let phase = monitor[1].clamp(0., 1.);
    p.fill(super::rect(245, 198, 50, 2), EDGE);
    p.fill(super::rect(245 + bar(46, phase), 197, 4, 4), TEAL);
    for (i, label) in KITS.into_iter().enumerate() {
        let r = kit_box(i);
        let stock = telemetry[STOCK_FIELDS[i]] as u8;
        let accent = if stock > 0 { TEAL } else { MUTED };
        p.fill(r, if controls.kit == i { EDGE } else { panel });
        p.fill(super::rect(r.x, r.y + r.h - 1, r.w, 1), accent);
        p.text(r.x + 4, r.y + 4, label, accent);
        p.text(442, r.y + 4, &format!("x{stock}"), accent);
    }
    p.panel_button(APPLY, "APPLY", AMBER, false);
    p.panel_button(STOP, "STOP", RED, false);
    let hint = match controls.kit {
        0 => "CLOSE ONE BLEED",
        1 => "BRACE ONE LIMB",
        2 => "DULL PAIN",
        3 => "BREATH / DULL PAIN",
        _ => "SLOW BLOOD LOSS",
    };
    p.text(312, 176, hint, MUTED);
}
fn bar(width: usize, fraction: f32) -> usize {
    (width as f32 * fraction.clamp(0., 1.)) as usize
}

pub(super) struct Paint<'a>(pub(super) &'a mut [Color]);
impl Paint<'_> {
    fn panel_button(&mut self, r: Rect, label: &str, accent: Color, selected: bool) {
        self.dim(r, if selected { EDGE } else { [18, 25, 29, 255] }, 240);
        self.fill(super::rect(r.x, r.y, r.w, 1), accent);
        self.text(
            r.x + (r.w.saturating_sub(label.len() * 8)) / 2,
            r.y + (r.h - 8) / 2,
            label,
            accent,
        );
    }

    pub(super) fn fill(&mut self, r: Rect, c: Color) {
        self.dim(r, c, 255);
    }
    pub(super) fn dim(&mut self, r: Rect, c: Color, a: u16) {
        for y in r.y..(r.y + r.h).min(HEIGHT) {
            for x in r.x..(r.x + r.w).min(WIDTH) {
                let p = &mut self.0[y * WIDTH + x];
                for i in 0..3 {
                    p[i] = ((u16::from(p[i]) * (255 - a) + u16::from(c[i]) * a) / 255) as u8;
                }
                // Transparent GPU HUD canvas uses premultiplied alpha. The
                // same formula preserves alpha 255 on the software path.
                p[3] = (a + u16::from(p[3]) * (255 - a) / 255) as u8;
            }
        }
    }
    pub(super) fn text(&mut self, x: usize, y: usize, s: &str, c: Color) {
        for (i, ch) in s.chars().enumerate() {
            if let Some(g) = glyph(ch) {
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
    pub(super) fn ring(&mut self, [cx, cy]: [f32; 2], r: f32, w: f32, c: Color, a: u16) {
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

/// Minimal live feedback so phone testers can distinguish render rate from its cap.
pub fn frame_counter(pixels: &mut [Color], fps: u16, gpu: bool) {
    let Some(pixels) = pixels.get_mut(..WIDTH * HEIGHT) else {
        return;
    };
    let mut hud = Paint(pixels);
    let marker = if gpu { "GPU" } else { "CPU" };
    let label = if fps == 0 {
        marker.to_string()
    } else {
        format!("{marker} {fps} FPS")
    };
    hud.dim(
        super::rect(7, 63, label.len() * 8 + 6, 11),
        [13, 19, 22, 255],
        116,
    );
    hud.text(12, 65, &label, if gpu { TEAL } else { AMBER });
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

/// Never capture a tap in an invisible purchase slot under the sight.
pub fn supply_balance(drill: &company_game::drill::Drill) -> Option<i64> {
    drill
        .dock_balance()
        .filter(|_| drill.sight() < 0.08 && drill.reload_progress() == 0.)
}

/// Portable scanner, shared by the software and GLES presentations.
pub fn station_overlay(
    pixels: &mut [Color],
    controls: &Controls,
    drill: &company_game::drill::Drill,
) {
    use company_game::drill::{
        shift::{Action, ITEMS},
        SPAWN,
    };
    use wolf_engine::guntest_map::WIDTH as W;
    // Only a confirmed world impact can light the diagonal hit ticks.
    if pixels.len() >= WIDTH * HEIGHT
        && !controls.med_open
        && drill.traces().any(|t| t.struck_target && t.age < 0.105)
    {
        let mut p = Paint(pixels);
        for i in 6..10 {
            for x in [240 - i, 240 + i] {
                for y in [108 - i, 108 + i] {
                    p.fill(super::rect(x, y, 2, 1), AMBER);
                }
            }
        }
    }
    let (Some((pos, missing)), Some(site)) = (drill.station(), drill.site()) else {
        return;
    };
    if controls.med_open || pixels.len() < WIDTH * HEIGHT {
        return;
    }
    let mut p = Paint(pixels);
    let panel = [12, 22, 26, 255];
    if let Some([first, second]) = drill.signal() {
        p.fill(super::rect(174, 53, 186, 26), panel);
        p.fill(super::rect(174, 53, 2, 26), AMBER);
        p.text(180, 57, first, AMBER);
        p.text(180, 68, second, WHITE);
    }
    p.fill(MODEL, panel);
    p.fill(super::rect(184, 19, 47, 9), panel);
    p.text(185, 20, drill.weapon_name(), TEAL);
    let (key, line, color) = if drill.health() == 0 {
        ("BILL", "GEAR +450 / BODY 0".to_owned(), RED)
    } else {
        match drill.action() {
            Some(Action::Valve) => {
                if let Some(t) = drill.air().and_then(|a| a.closing) {
                    p.fill(super::rect(154, 170, 172, 3), panel);
                    p.fill(super::rect(154, 170, (86. * t) as usize, 3), TEAL);
                    ("STOP", "НЕ ДВИГАЙСЯ / 2 С".to_owned(), TEAL)
                } else {
                    ("SEAL", "ПЕРЕКРЫТЬ / О2 +35 С".to_owned(), TEAL)
                }
            }
            Some(Action::Dock) if drill.objective().is_some() => {
                ("ВКД", "УЙТИ БЕЗ ЗАКАЗА".to_owned(), AMBER)
            }
            Some(Action::Dock) => ("ВКД", format!("ОЦЕНКА / {} КР", drill.cargo()), TEAL),
            Some(Action::Work(4, false))
                if matches!(
                    site,
                    wolf_engine::noon::Site::Mine | wolf_engine::noon::Site::Pit
                ) =>
            {
                if let Some(x) = drill.bore_progress() {
                    p.fill(super::rect(154, 170, 172, 3), panel);
                    p.fill(super::rect(154, 170, (172. * x) as usize, 3), AMBER);
                    ("STOP", format!("БУР {:02}% / ШУМ", (x * 100.) as u8), AMBER)
                } else {
                    ("BORE", "БУРИТЬ ЖИЛУ".to_owned(), TEAL)
                }
            }
            Some(Action::Work(i, scan)) => (
                if scan { "SCAN" } else { "TAKE" },
                format!("{} / ПО ЗАКАЗУ", ITEMS[i].name),
                TEAL,
            ),
            Some(Action::Locked) => ("----", "СНАЧАЛА К РАМКЕ".to_owned(), RED),
            Some(Action::Recover(i)) => (
                "TAKE",
                format!(
                    "{} / RECOVER",
                    ARMS[wolf_engine::guntest_weapon::guard_role(i)].0
                ),
                TEAL,
            ),
            Some(Action::Take(0)) if site == wolf_engine::noon::Site::Vault => {
                ("TAKE", "COIL / БЕЗ +240 КР".to_owned(), AMBER)
            }
            Some(Action::Take(0)) => ("TAKE", "COIL / МАЯК И ПУТЬ ВЫКЛ".to_owned(), AMBER),
            Some(Action::Take(i)) => (
                "TAKE",
                format!("КАРГО / {} {} КР", ITEMS[i].name, ITEMS[i].price),
                AMBER,
            ),
            None if drill.fulfilled() => {
                ("----", format!("ОЦЕНКА {} / В ШЛЮЗ", drill.cargo()), TEAL)
            }
            None if drill.objective().is_some() => {
                ("----", format!("ЛОМ {} / К РАМКЕ", drill.cargo()), WHITE)
            }
            None if missing.count_ones() as usize == ITEMS.len() => {
                ("----", format!("BAG {} / TO DOCK", drill.cargo()), TEAL)
            }
            None => ("----", format!("BAG {} / FIND AMBER", drill.cargo()), MUTED),
        }
    };
    if let Some(balance) = supply_balance(drill).filter(|_| !controls.treating) {
        p.fill(super::rect(173, 111, 173, 11), panel);
        p.text(
            175,
            112,
            &format!("BUY / {} CR", balance.min(99999999)),
            WHITE,
        );
        for item in Supply::ALL {
            let r = supply_slot(item);
            let name = item.offer().0;
            let price = drill.issue_cost(item);
            let done = drill.supplied(item);
            let color = if done {
                TEAL
            } else if balance >= price {
                AMBER
            } else {
                MUTED
            };
            p.fill(r, panel);
            p.fill(super::rect(r.x, r.y, r.w, 1), color);
            if let Some(stock) = drill.medical_stock(item) {
                let label = match item {
                    Supply::Splints => "SPLNT",
                    Supply::Relief => "PAIN",
                    _ => name,
                };
                p.text(r.x + 2, r.y + 4, label, WHITE);
                let cost = if done {
                    format!("x{stock}")
                } else {
                    format!("{price}/{stock}")
                };
                p.text(r.x + 2, r.y + 15, &cost, color);
                continue;
            }
            p.text(r.x + 6, r.y + 4, name, WHITE);
            let cost = if done {
                if Supply::GUNS.contains(&item) && drill.weapon_name() != name {
                    "LOCKED"
                } else {
                    "ISSUED"
                }
                .to_owned()
            } else if price == 0 {
                "OWNED".to_owned()
            } else {
                format!("{price} CR")
            };
            p.text(r.x + 6, r.y + 15, &cost, color);
        }
    }
    p.text(MODEL.x + 7, MODEL.y + 9, key, color);
    p.fill(super::rect(150, 176, 180, 11), panel);
    p.text(240 - line.chars().count() * 4, 178, &line, color);
    p.fill(super::rect(106, 56, 64, 66), panel);
    if site == wolf_engine::noon::Site::Vault {
        p.text(
            108,
            112,
            &format!("17  {}/3", drill.completed_steps()),
            if drill.guide_powered() { TEAL } else { AMBER },
        );
    } else {
        p.text(108, 112, site.name(), TEAL);
    }
    for (i, &wall) in site.grid().iter().enumerate() {
        if wall {
            p.fill(super::rect(107 + i % W * 2, 57 + i / W * 2, 2, 2), MUTED);
        }
    }
    let dot = |v: wolf_engine::Vec2| {
        super::rect(106 + (2. * v.x) as usize, 56 + (2. * v.y) as usize, 3, 3)
    };
    if drill.guide_powered() {
        for (x, y) in site.guide(pos, drill.objective().map(|(i, _)| i)) {
            p.fill(super::rect(107 + 2 * x, 57 + 2 * y, 1, 1), TEAL);
        }
    }
    if let Some(a) = drill.air() {
        let ink = if a.lock {
            TEAL
        } else if a.left <= 25. {
            RED
        } else if a.leaking {
            AMBER
        } else {
            TEAL
        };
        let label = if a.lock {
            "ШЛЮЗ"
        } else if a.left <= 0. {
            "ГИПОКСИЯ"
        } else if a.left <= 25. {
            "В ШЛЮЗ!"
        } else if a.leaking {
            "УТЕЧКА / +"
        } else if a.sealed {
            "ГЕРМЕТИЧНО"
        } else {
            "ВЕНТИЛЬ +"
        };
        p.dim(super::rect(7, 74, 94, 26), super::BLACK, 204);
        p.text(
            12,
            76,
            &format!(
                "O2 {:03}C {}",
                a.left.ceil() as i32,
                if a.reserve { "+45" } else { "" }
            ),
            ink,
        );
        p.fill(super::rect(12, 85, 84, 3), MUTED);
        p.fill(
            super::rect(12, 85, (84. * a.left / a.capacity) as usize, 3),
            ink,
        );
        p.text(12, 90, label, ink);
        if !a.lock && drill.hostile_count() > 0 {
            if let Some(t) = a.beacon {
                p.dim(super::rect(7, 100, 94, 11), super::BLACK, 204);
                p.text(
                    12,
                    101,
                    &format!("МАЯК / {:02}С", t.ceil() as u8),
                    if t <= 5. { RED } else { AMBER },
                );
            }
        }
        if !a.sealed {
            let v = dot(site.vent());
            p.fill(super::rect(v.x - 2, v.y, 7, 3), super::BLACK);
            p.fill(super::rect(v.x, v.y - 2, 3, 7), super::BLACK);
            p.fill(super::rect(v.x - 2, v.y + 1, 7, 1), TEAL);
            p.fill(super::rect(v.x + 1, v.y - 2, 1, 7), TEAL);
        }
    }
    p.fill(dot(SPAWN), TEAL);
    for (i, v) in site.loot().into_iter().enumerate() {
        if missing & (1 << i) == 0 {
            p.fill(dot(v), AMBER);
        }
    }
    for a in drill.enemy_frames().filter(|a| a.health == 0 && !a.looted) {
        p.fill(dot(a.pos), [145, 195, 255, 255]);
    }

    if let Some((i, scan)) = drill.objective() {
        let point = dot(site.loot()[i]);
        let x = point.x - 2;
        let y = point.y - 2;
        for delta in [0, 6] {
            p.fill(super::rect(x + delta, y, 1, 7), WHITE);
            p.fill(super::rect(x, y + delta, 7, 1), WHITE);
        }
        p.fill(super::rect(106, 122, 90, 11), panel);
        if i == 4
            && matches!(
                site,
                wolf_engine::noon::Site::Mine | wolf_engine::noon::Site::Pit
            )
        {
            p.text(108, 124, "BORE ORE", AMBER);
        } else {
            p.text(
                108,
                124,
                &format!("{} {}", if scan { "SCAN" } else { "TAKE" }, ITEMS[i].name),
                TEAL,
            );
        }
    } else if drill.fulfilled() {
        p.fill(super::rect(106, 122, 90, 11), panel);
        p.text(108, 124, "ЦЕЛЬ / ВКД", TEAL);
    }
    let (s, c) = drill.view().yaw.sin_cos();
    let marker = dot(pos);
    p.fill(marker, WHITE);
    p.fill(
        super::rect(
            (marker.x as f32 + 1. + s * 4.) as usize,
            (marker.y as f32 + 1. + c * 4.) as usize,
            2,
            2,
        ),
        TEAL,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn android_counter_preserves_air_readout_on_both_renderers() {
        let d = company_game::drill::shift::Payroll::default()
            .depart(company_game::story::Flight::Relay, None)
            .unwrap();
        let mut base = vec![[0; 4]; WIDTH * HEIGHT];
        station_overlay(&mut base, &Controls::default(), &d);
        assert!(base[76 * WIDTH..84 * WIDTH]
            .chunks(WIDTH)
            .any(|row| row[12..96].contains(&TEAL)));
        for gpu in [false, true] {
            let mut pixels = base.clone();
            frame_counter(&mut pixels, 120, gpu);
            for (a, b) in pixels.iter().zip(&base) {
                if a != b {
                    assert_eq!(b[3], 0, "FPS would overwrite a station instrument");
                }
            }
        }
    }
    #[test]
    fn triage_releases_combat_fingers_and_emits_treatment_once() {
        let mut h = Controls::default();
        h.down(1, [425., 28.]);
        h.down(2, [125., 199.]);
        h.up(2, [125., 199.]);
        assert!(!h.take_input().fire);
        h.down(2, [20., 154.]);
        h.up(2, [20., 154.]);
        h.down(2, [331., 87.]);
        h.up(2, [331., 87.]);
        h.down(2, [350., 159.]);
        h.up(2, [350., 159.]);
        assert_eq!(h.take_input().treatment, 13);
        assert_eq!(h.take_input().treatment, 0);
        h.down(2, [350., 191.]);
        h.up(2, [350., 191.]);
        assert_eq!(h.take_input().treatment, -1);
        h.down(2, [440., 25.]);
        h.up(2, [440., 25.]);
        assert!(!h.take_input().fire);
    }

    #[test]
    fn sprint_uses_outer_stick_and_jump_is_a_release_edge() {
        let mut h = Controls::default();
        h.down(1, [63., 164.]);
        h.moved(1, [63., 145.]);
        assert!(!h.take_input().sprint);
        h.moved(1, [63., 124.]);
        assert!(h.take_input().sprint);
        h.down(2, [56., 35.]);
        assert!(!h.take_input().jump);
        h.up(2, [56., 35.]);
        assert!(h.take_input().jump);
        assert!(!h.take_input().jump);
        h.cancel();
        assert!(!h.take_input().sprint);
    }

    #[test]
    fn photo_is_a_single_release_edge_and_never_fires() {
        let mut h = Controls::default();
        h.down(7, [240., 202.]);
        h.up(7, [400., 135.]);
        assert!(!h.take_capture());
        h.down(7, [240., 202.]);
        assert!(!h.take_capture());
        h.up(7, [240., 202.]);
        assert!(h.take_capture());
        assert!(!h.take_capture());
        assert!(!h.take_input().fire);
    }

    #[test]
    fn ads_and_light_toggle_on_release_without_stealing_existing_controls() {
        let mut h = Controls::default();
        h.down(1, [374., 117.]);
        assert!(!h.take_input().ads);
        h.up(1, [330., 117.]);
        assert!(!h.take_input().ads);
        h.down(1, [374., 117.]);
        h.up(1, [374., 117.]);
        assert!(h.take_input().ads);
        assert!(h.take_input().ads);
        h.down(2, [446., 84.]);
        h.up(2, [446., 84.]);
        assert!(h.take_input().light);
        h.down(3, [435., 32.]);
        let input = h.take_input();
        assert!(input.fire && input.ads && input.light);
        h.cancel();
        let input = h.take_input();
        assert!(!input.fire && !input.ads && !input.light);
    }

    #[test]
    fn portrait_gate_only_captures_the_visible_exit() {
        let mut h = Controls::default();
        h.portrait_down(1, [430., 28.]);
        h.up(1, [430., 28.]);
        assert!(!h.take_input().fire);
        h.portrait_down(1, [387., 51.]);
        h.up(1, [387., 51.]);
        assert!(!h.take_model());
        h.portrait_down(1, [384., 199.]);
        h.up(1, [384., 199.]);
        assert!(h.take_exit());
        h.down(1, [125., 199.]);
        h.up(1, [125., 199.]);
        h.portrait_down(1, [384., 199.]);
        h.up(1, [384., 199.]);
        assert!(h.take_exit());
    }

    #[test]
    fn inspector_capture_rotates_without_triggering_back_or_leaking_input() {
        let mut h = Controls::default();
        h.down(6, [387., 51.]);
        h.up(6, [387., 51.]);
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
    fn dungeon_look_uses_raw_pixels_without_event_or_accumulator_clamps() {
        let sample = |scale, points: &[[f32; 2]]| {
            let mut h = Controls::default();
            h.set_look_scale(scale);
            h.down(4, [300., 100.]);
            for &point in points {
                h.moved(4, point);
            }
            let input = h.take_input();
            let empty = h.take_input();
            assert_eq!((empty.look_x, empty.look_y), (0., 0.));
            [input.look_x, input.look_y]
        };
        for actual in [
            sample(2., &[[450., 70.]]),
            sample(2., &[[301., 99.], [365., 95.], [450., 70.]]),
            sample(3., &[[400., 80.]]),
        ] {
            assert!((actual[0] - 1.2).abs() < 0.000_01, "{actual:?}");
            assert!((actual[1] - 0.24).abs() < 0.000_01, "{actual:?}");
        }
        assert_eq!(sample(f32::NAN, &[[301., 101.]]), [0.004, -0.004]);
    }

    #[test]
    fn four_fingers_capture_and_input_does_not_stick() {
        let mut h = Controls::default();
        h.down(1, [40., 163.]);
        h.moved(1, [60., 134.]);
        h.down(2, [300., 100.]);
        h.moved(2, [320., 90.]);
        h.down(3, [104., 32.]);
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
        h.down(0, [387., 23.]);
        h.up(0, [100., 150.]);
        assert!(!h.take_input().reload);
        h.down(0, [387., 23.]);
        h.up(0, [387., 23.]);
        assert!(h.take_input().reload);
        assert!(!h.take_input().reload);
        h.down(0, [429., 30.]);
        h.up(0, [429., 30.]);
        assert!(h.take_input().fire);
        assert!(!h.take_input().fire);
    }

    #[test]
    fn independent_grip_holds_and_slides_with_both_thumbs_busy() {
        let mut h = Controls::default();
        h.set_four(true);
        for (id, p) in [
            (3, [61., 161.]),
            (8, [346., 122.]),
            (11, [47., 33.]),
            (0, [445., 31.]),
        ] {
            h.down(id, p);
        }
        h.moved(3, [61., 122.]);
        h.moved(8, [362., 120.]);
        h.moved(11, [70., 33.]);
        let a = h.take_step(1);
        assert!(a.forward > 0.9 && !a.sprint && a.look_x != 0. && a.ads && a.lean > 0.9 && a.fire);
        h.up(11, [47., 33.]);
        let b = h.take_step(1);
        assert!(b.fire && !b.ads && b.lean == 0.);
        h.cancel();
        assert!(!h.take_step(1).fire);
        h.down(9, [47., 33.]);
        for _ in 0..25 {
            assert!(h.take_step(1).ads);
        }
        h.up(9, [47., 33.]);
        assert!(!h.take_step(1).ads);
        h.down(9, [47., 33.]);
        h.up(9, [47., 33.]);
        assert!(h.take_step(1).ads);
    }
}
