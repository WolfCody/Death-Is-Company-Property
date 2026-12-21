// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
const DESK: Rect = rect(359, 92, 111, 32);
const SERVICE: Rect = rect(359, 128, 111, 32);
impl Ship {
    pub(super) fn dock_keys(&self, t: &Terminal) -> [Option<Key>; 7] {
        use Action::*;
        use Port::*;
        let book = &t.payroll.book;
        let here = self.walk.nearest();
        let mut keys = [
            Some(Key(EXIT, Exit, "МЕНЮ")),
            Some(Key(
                PRIMARY,
                Enter,
                if here == Some(Board) {
                    "НА БОРТ >"
                } else {
                    "НА ПТ-6 >"
                },
            )),
            None,
            None,
            Some(Key(rect(359, 60, 111, 30), Exchange, "БИРЖА >")),
            (!book.pending()).then_some(Key(rect(10, 48, 93, 32), Page(Deck::Cargo(0)), "КАРГО >")),
            (!book.pending()).then_some(Key(
                rect(10, 82, 93, 30),
                Page(Deck::Induction),
                "ПАМЯТКА",
            )),
        ];
        let pos = self.walk.position;
        let reception = pos.y.abs() < 1.4 && pos.x.abs() < 1.24;
        if book.pending() {
            keys[2] = Some(Key(SERVICE, Page(Deck::Manifest), "МАНИФЕСТ"));
            keys[3] = Some(Key(DESK, Page(Deck::Appraisal), "ПРИЁМКА"));
        } else if reception {
            keys[2] = Some(Key(SERVICE, Dispatch, "ПУЛЬТ / РЕЙС"));
            keys[3] = Some(Key(DESK, Page(Deck::Appraisal), "ПРИЁМКА"));
        } else {
            let k = match here {
                Some(Weigh) => Key(SERVICE, Page(Deck::Appraisal), "ПРИЁМКА"),
                Some(Orders) => Key(SERVICE, Dispatch, "ПУЛЬТ / РЕЙС"),
                Some(Gear) => Key(SERVICE, Page(Deck::Guns), "ОРУЖЕЙНАЯ"),
                Some(Scan) => Key(SERVICE, Page(Deck::Scan), "СКАНЕР"),
                Some(Logs) => Key(SERVICE, Page(Deck::Journal(book.done())), "ЖУРНАЛ"),
                Some(Link) => Key(SERVICE, Call, "ВЫЗОВ АЛЛЫ"),
                _ => return keys,
            };
            keys[2] = Some(k);
        }
        keys
    }

    pub(super) fn dock_hud(&self, t: &Terminal, p: &mut Paint<'_>) {
        let pos = self.walk.position;
        let copper = [255, 193, 119, 255];
        let wine = [53, 10, 16, 255];
        p.dim(rect(110, 8, 260, 22), BLACK, 206);
        p.fill(rect(110, 8, 3, 22), RED);
        p.text(120, 15, "ОЛОВО / ДОК 06", WHITE);
        let amount = format!("{} КР", t.payroll.cash.min(999999));
        p.text(359 - amount.chars().count() * 8, 15, &amount, copper);
        if t.save_error {
            p.text(239, 15, "! СБОЙ", RED);
        }
        p.dim(rect(391, 8, 79, 53), BLACK, 202);
        let map = |x: f32, y: f32| [(430. + x * 5.9) as usize, (47. - y * 2.75) as usize];
        for item in self.walk.fittings() {
            let [x, y] = map(item.center.x, item.center.y);
            let ink = if item.port == Some(Port::Board) {
                copper
            } else if item.port == self.walk.nearest() {
                WHITE
            } else {
                TEAL
            };
            p.fill(rect(x - 3, y - 2, 7, 4), ink);
        }
        let [x, y] = map(pos.x, pos.y);
        let (s, c) = self.walk.yaw.sin_cos();
        p.ring([x as f32, y as f32], 2.7, 2.7, WHITE, 255);
        for i in 1..7 {
            p.fill(
                rect(
                    (x as f32 + s * i as f32) as usize,
                    (y as f32 - c * i as f32) as usize,
                    2,
                    2,
                ),
                WHITE,
            );
        }
        if pos.y < 2.4 && pos.x.abs() < 3.2 || self.walk.nearest() == Some(Port::Weigh) {
            let [a, b] = t.greeting();
            p.dim(rect(108, 160, 218, 47), wine, 226);
            p.fill(rect(108, 160, 2, 47), RED);
            p.text(117, 166, "НИКА / ПРИЁМКА", copper);
            p.text(117, 179, &a, WHITE);
            p.text(117, 192, &b, WHITE);
        } else {
            let hint = match self.walk.nearest() {
                Some(Port::Board) => "ТРАП / ПТ-6 ПОЛСТАВКИ",
                Some(port) => port.name(),
                None => "ПО ОГНЯМ К КОРАБЛЮ",
            };
            p.dim(rect(110, 185, 216, 22), BLACK, 200);
            p.text(218 - hint.chars().count() * 4, 192, hint, copper);
        }
    }
}
