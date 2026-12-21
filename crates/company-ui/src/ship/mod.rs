// SPDX-License-Identifier: GPL-3.0-or-later
//! PT-6. One view of the campaign log, wallet, radio and work orders.
mod exchange;
mod geometry;
mod helm;
mod port;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scene {
    Deck,
    Dock,
    Belt,
    Freezer,
    Exterior(wolf_engine::noon::Site, [company_game::eva::Status; 3]),
}
impl Scene {
    pub fn index(self) -> usize {
        match self {
            Self::Deck => 0,
            Self::Dock => 1,
            Self::Belt => 2,
            Self::Freezer => 3,
            Self::Exterior(..) => 4,
        }
    }
    pub fn hull(self) -> Hull {
        match self {
            Self::Deck => Hull::default(),
            Self::Dock => Hull::dock(),
            Self::Belt => Hull::belt(),
            Self::Freezer => Hull::freezer(),
            Self::Exterior(site, locks) => Hull::exterior(site, locks),
        }
    }
}
use super::{
    hud::{self, Paint},
    rect, Deck, Flight, RadioPage, Rect, Screen, Terminal, AMBER, BLACK, MUTED, RED, TEAL, WHITE,
};
use crate::test_scene::Camera;
use company_game::{
    ship::{Port, Walk},
    story::POSTS,
};
pub use geometry::Hull;
pub use helm::Signal;

const EXIT: Rect = rect(9, 8, 88, 33);
const PRIMARY: Rect = rect(333, 164, 137, 43);
const SECOND: Rect = rect(333, 120, 137, 37);
const STICK: [f32; 2] = [60., 158.];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Action {
    Exit,
    Enter,
    Exchange,
    Helm,
    Dispatch,
    Page(Deck),
    Meal,
    Call,
}
#[derive(Clone, Copy, PartialEq, Eq)]
struct Key(Rect, Action, &'static str);

#[derive(Default)]
pub struct Ship {
    pub walk: Walk,
    board: Option<exchange::Board>,
    stick: Option<(i32, [f32; 2])>,
    look: Option<(i32, [f32; 2])>,
    press: Option<(i32, Option<Port>, Key)>,
    denied: bool,
    helm: Option<helm::Helm>,
}
impl Ship {
    pub fn take_signal(&mut self) -> Option<Signal> {
        self.helm.as_mut()?.signal.take()
    }
    pub fn camera(&self) -> Camera {
        if let Some(h) = &self.helm {
            return h.camera();
        }
        Camera {
            x: self.walk.position.x,
            y: self.walk.position.y,
            z: 1.63 + self.walk.bob,
            yaw: self.walk.yaw,
            pitch: self.walk.pitch,
            roll: 0.,
        }
    }
    pub fn scene(&self) -> Scene {
        if self.helm.as_ref().is_some_and(|h| h.drone().is_some()) {
            Scene::Freezer
        } else if self.helm.is_some() {
            Scene::Belt
        } else if self.walk.is_dock() {
            Scene::Dock
        } else {
            Scene::Deck
        }
    }
    pub fn flags(&self, t: &Terminal) -> u8 {
        if let Some(h) = &self.helm {
            return h.depleted(t);
        }
        Self::links(t)
    }
    pub fn links(t: &Terminal) -> u8 {
        POSTS.iter().enumerate().fold(0, |mask, (i, (number, _))| {
            mask | (u8::from(t.payroll.book.kept(*number)) << i)
        })
    }
    pub fn sync(&mut self, screen: Screen) {
        if screen != Screen::Exchange {
            self.board = None;
        }
        if matches!(screen, Screen::Orbit | Screen::Recall | Screen::Helm) {
            self.helm.get_or_insert_with(helm::Helm::default).paused = screen == Screen::Recall;
            return;
        }
        self.helm = None;
        match screen {
            Screen::Dock if !self.walk.is_dock() => {
                self.cancel();
                self.walk = Walk::dock();
            }
            Screen::Walk if self.walk.is_dock() => {
                self.cancel();
                self.walk = Walk::default();
            }
            _ => (),
        }
    }
    fn keys(&self, t: &Terminal) -> [Option<Key>; 7] {
        use Action::*;
        use Port::*;
        if self.walk.is_dock() {
            return self.dock_keys(t);
        }
        let mut keys = [
            Some(Key(EXIT, Exit, "< В ДОК")),
            None,
            None,
            None,
            None,
            None,
            None,
        ];
        let book = &t.payroll.book;
        let port = self.walk.nearest();
        if book.pending() {
            if port == Some(Winch) {
                keys[1] = Some(Key(PRIMARY, Page(Deck::Manifest), "МАНИФЕСТ >"));
            }
            return keys;
        }
        let story = if book.ending().is_some() {
            Deck::Journal(book.done())
        } else if book.done() == 0 && port == Some(Bridge) {
            Deck::Handover
        } else {
            Deck::Order(Flight::Story)
        };
        let (action, label) = match port {
            Some(Bridge) => {
                keys[3] = Some(Key(rect(319, 78, 100, 36), Helm, "В ПОЯС >"));
                keys[2] = Some(Key(SECOND, Page(Deck::Guns), "ОРУЖЕЙНАЯ"));
                (
                    Page(story),
                    if book.ending().is_some() {
                        "ЭПИЛОГ"
                    } else {
                        "НАРЯД >"
                    },
                )
            }
            Some(Hatch) => {
                keys[2] = Some(Key(SECOND, Page(Deck::Scan), "СКАНЕР"));
                let target = t.planned.map_or(story, Deck::Order);
                (
                    Page(target),
                    if matches!(target, Deck::Journal(_)) {
                        "ЭПИЛОГ"
                    } else {
                        "НА ВЫХОД >"
                    },
                )
            }
            Some(Radio) => {
                keys[2] = Some(Key(SECOND, Page(Deck::Scan), "СКАНЕР"));
                (Call, "ВЫЗОВ АЛЛЫ")
            }
            Some(Rack) => (Page(Deck::Journal(book.done())), "ЛИНИИ / ЖУРНАЛ"),
            Some(Winch) => {
                if t.receipt
                    .as_ref()
                    .is_some_and(|r| !r.lost && (t.flight != Flight::Story || !r.fulfilled))
                {
                    keys[2] = Some(Key(SECOND, Page(Deck::Report), "ПОСЛЕДНИЙ ЧЕК"));
                }
                (Page(Deck::Scan), "ИСКАТЬ ГРУЗ")
            }
            Some(Bath) if t.receipt.as_ref().is_some_and(|r| r.lost) => {
                (Page(Deck::Report), "АКТ ВОЗВРАТА")
            }
            Some(Bath) => (Page(Deck::Journal(book.done())), "ЖУРНАЛ"),
            Some(Mess) if !t.payroll.meal && t.payroll.market.vouchers > 0 => {
                (Meal, "СУП ПО ТАЛОНУ")
            }
            Some(Mess) if !t.payroll.meal => (Meal, "СУП / 120 КР"),
            _ => return keys,
        };
        keys[1] = Some(Key(PRIMARY, action, label));
        keys
    }
    fn hit(&self, t: &Terminal, [x, y]: [f32; 2]) -> Option<Key> {
        self.keys(t).into_iter().flatten().find(|Key(r, ..)| {
            (r.x as f32..(r.x + r.w) as f32).contains(&x)
                && (r.y as f32..(r.y + r.h) as f32).contains(&y)
        })
    }
    pub fn cancel(&mut self) {
        if let Some(b) = &mut self.board {
            b.cancel();
        }
        if let Some(h) = &mut self.helm {
            h.cancel();
        }
        self.stick = None;
        self.look = None;
        self.press = None;
        self.denied = false;
    }
    pub fn tick(&mut self) -> bool {
        if self.board.is_some() {
            return false;
        }
        if let Some(h) = &mut self.helm {
            h.tick();
            return false;
        }
        let step = self.walk.tick(self.stick.map_or([0., 0.], |(_, v)| v));
        if self.walk.nearest() != Some(Port::Mess) {
            self.denied = false;
        }
        step
    }
    pub fn down(&mut self, t: &Terminal, id: i32, p: [f32; 2]) {
        if !(0. ..hud::WIDTH as f32).contains(&p[0]) || !(0. ..hud::HEIGHT as f32).contains(&p[1]) {
            return;
        }
        if let Some(h) = &mut self.helm {
            h.down(t, id, p);
            return;
        }
        if let Some(b) = &mut self.board {
            b.down(id, p);
            return;
        }
        if let Some(k) = self.hit(t, p) {
            self.press.get_or_insert((id, self.walk.nearest(), k));
        } else if p[0] < 135. && p[1] > 90. {
            self.stick.get_or_insert((id, Self::axis(p)));
        } else {
            self.look.get_or_insert((id, p));
        }
    }
    fn axis(p: [f32; 2]) -> [f32; 2] {
        let x = p[0] - STICK[0];
        let y = STICK[1] - p[1];
        let len = x.hypot(y);
        let scale = ((len - 5.) / 32.).clamp(0., 1.) / len.max(1.);
        [x * scale, y * scale]
    }
    pub fn moved(&mut self, id: i32, p: [f32; 2], scale: f32) {
        if !p.into_iter().all(f32::is_finite) {
            return;
        }
        if let Some(h) = &mut self.helm {
            h.moved(id, p, scale);
            return;
        }
        if let Some((_, v)) = self.stick.as_mut().filter(|(who, _)| *who == id) {
            *v = Self::axis(p);
        }
        if let Some((_, last)) = self.look.as_mut().filter(|(who, _)| *who == id) {
            let k = scale * hud::LOOK_RADIANS_PER_PIXEL;
            self.walk.turn((p[0] - last[0]) * k, (p[1] - last[1]) * k);
            *last = p;
        }
    }
    pub fn up(&mut self, t: &mut Terminal, id: i32, p: [f32; 2]) {
        if let Some(b) = &mut self.board {
            b.up(t, id, p);
            return;
        }
        if let Some(h) = &mut self.helm {
            h.up(t, id, p);
            return;
        }
        if self.look.is_some_and(|(owner, _)| owner == id) {
            self.look = None;
        }
        if self.stick.is_some_and(|(owner, _)| owner == id) {
            self.stick = None;
        }
        let Some((_, port, k)) = self.press.filter(|(owner, ..)| *owner == id) else {
            return;
        };
        self.press = None;
        if port != self.walk.nearest() || Some(k) != self.hit(t, p) {
            return;
        }
        t.notice = None;
        t.at_hatch = port == Some(Port::Hatch);
        match k.1 {
            Action::Exit => {
                t.back();
            }
            Action::Exchange => {
                self.board = Some(exchange::Board::new(&t.payroll.market));
                t.screen = Screen::Exchange;
            }
            Action::Helm => {
                t.screen = Screen::Helm;
            }
            Action::Enter => {
                t.from_ship = true;
                t.counter = None;
                t.screen = Screen::Walk;
            }
            Action::Dispatch => {
                t.counter = None;
                t.open_bridge();
            }

            Action::Page(page) => {
                if self.walk.is_dock() {
                    t.counter = Some(page);
                }
                t.arm_return = Deck::Home;
                t.screen = Screen::Bridge(page);
            }
            Action::Call => {
                if self.walk.is_dock() {
                    t.counter = Some(Deck::Home);
                }
                t.radio_return = Some(Deck::Home);
                t.screen = Screen::Radio(RadioPage::Incoming);
            }
            Action::Meal => {
                self.denied = !t.payroll.buy_meal(t.gun);
                return;
            }
        }
        self.cancel();
    }
    pub fn overlay(&self, t: &Terminal, pixels: &mut [[u8; 4]]) {
        if pixels.len() < hud::WIDTH * hud::HEIGHT {
            return;
        }
        let mut p = Paint(pixels);
        if let Some(b) = &self.board {
            b.overlay(t, &mut p);
            return;
        }
        if let Some(h) = &self.helm {
            h.overlay(t, &mut p);
            return;
        }
        if self.walk.is_dock() {
            self.dock_hud(t, &mut p);
        } else {
            self.deck_hud(t, &mut p);
        }
        p.ring(STICK, 43., 42., BLACK, 90);
        p.ring(STICK, 43., 1.5, TEAL, 177);
        let [x, y] = self.stick.map_or([0., 0.], |(_, a)| a);
        p.ring(
            [STICK[0] + x * 29., STICK[1] - y * 29.],
            11.,
            11.,
            TEAL,
            197,
        );
        for k @ Key(area, _, label) in self.keys(t).into_iter().flatten() {
            let selected = self.press.is_some_and(|(_, _, key)| key == k);
            let ink = if area == PRIMARY { AMBER } else { TEAL };
            p.dim(area, if selected { ink } else { BLACK }, 223);
            p.fill(rect(area.x, area.y, area.w, 2), ink);
            p.text(
                area.x + (area.w - label.chars().count() * 8) / 2,
                area.y + (area.h - 8) / 2,
                label,
                if selected { BLACK } else { ink },
            );
        }
    }
    fn deck_hud(&self, t: &Terminal, p: &mut Paint<'_>) {
        let here = self.walk.nearest();
        let y = self.walk.position.y;
        let room = if y > 12. {
            "01 / РУБКА"
        } else if y > 6. {
            "02 / БЫТ"
        } else {
            "03 / ТРЮМ"
        };
        p.dim(rect(114, 8, 252, 22), BLACK, 200);
        p.fill(rect(114, 8, 3, 22), AMBER);
        p.text(124, 15, room, WHITE);
        let cash = format!("{} КР", t.payroll.cash.min(999999));
        p.text(354 - 8 * cash.chars().count(), 15, &cash, TEAL);
        if t.save_error {
            p.text(207, 15, "СБОЙ ЗАПИСИ", RED);
        } else if t.payroll.meal {
            p.text(219, 15, "СУП +", AMBER);
        }
        // The chart is nose-up even when looking back at the hatch.
        p.dim(rect(423, 8, 47, 101), BLACK, 212);
        for h in [14, 44, 74, 104] {
            p.fill(rect(427, h, 39, 1), [66, 85, 88, 255]);
        }
        for x in [427, 465] {
            p.fill(rect(x, 14, 1, 90), MUTED);
        }
        let map = |x: f32, y: f32| [(446. + 5. * x) as usize, (104. - 5. * y) as usize];
        for item in self.walk.fittings() {
            if let Some(device) = item.port {
                let [x, y] = map(item.center.x, item.center.y);
                let goal = if t.payroll.book.pending() {
                    Port::Winch
                } else {
                    Port::Hatch
                };
                p.fill(
                    rect(x - 2, y - 2, 5, 5),
                    if device == goal {
                        AMBER
                    } else if here == Some(device) {
                        WHITE
                    } else {
                        TEAL
                    },
                );
            }
        }
        let [mx, my] = map(self.walk.position.x, y);
        let (s, c) = self.walk.yaw.sin_cos();
        for i in 1..=7 {
            p.fill(
                rect(
                    (mx as f32 + i as f32 * s) as usize,
                    (my as f32 - i as f32 * c) as usize,
                    2,
                    2,
                ),
                WHITE,
            );
        }
        p.ring([mx as f32, my as f32], 3., 3., WHITE, 255);
        let hint = if t.payroll.book.pending() {
            "МАНИФЕСТ / К ЛЕБЁДКЕ".into()
        } else {
            match here {
                Some(Port::Bath) => format!(
                    "ВОЗВРАТЫ {} / ДОЛГ {}",
                    t.payroll.returns.min(999),
                    t.payroll.debt.min(999999)
                ),
                Some(Port::Mess) if self.denied => "МАЛО КР / ПРОВЕРЬ ОРУЖИЕ".into(),
                Some(Port::Mess) if t.payroll.meal => "СУП ОПЛАЧЕН НА ОДИН РЕЙС".into(),
                Some(Port::Mess) if t.payroll.market.vouchers > 0 => {
                    format!("ТАЛОНЫ КЛИНИКИ / {}", t.payroll.market.vouchers)
                }
                Some(Port::Mess) => "ДЫХАНИЕ +25% НА ОДИН РЕЙС".into(),
                Some(Port::Rack) => format!("СВЯЗЬ С ДЕЖУРНЫМИ {}/6", t.payroll.book.links()),
                Some(Port::Hatch) => "ШЛЮЗ / ПРОВЕРИТЬ НАРЯД".into(),
                Some(Port::Radio) => "БОРТОВАЯ СВЯЗЬ".into(),
                _ if t.planned.is_some() => "К ШЛЮЗУ / ЖЁЛТАЯ МЕТКА".into(),
                Some(Port::Bridge) => "ДОБЫЧА РУДЫ / В ПОЯС >".into(),
                Some(Port::Winch) => "ЛЕБЁДКА / ТРЮМ СВОБОДЕН".into(),
                _ => "ПРОВЕДИ СПРАВА ДЛЯ ОБЗОРА".into(),
            }
        };
        p.dim(rect(108, 185, 219, 22), BLACK, 195);
        p.text(
            217 - hint.chars().count() * 4,
            192,
            &hint,
            if self.denied { RED } else { WHITE },
        );
    }
}
