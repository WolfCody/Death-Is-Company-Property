// SPDX-License-Identifier: GPL-3.0-or-later
//! PT-6 bridge. The same keys paint the controls and route touch releases.
use super::*;
use company_game::{
    drill::{shift::ITEMS, Drill},
    story::{Ending, CHAPTERS, JOBS, POSTS},
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Deck {
    #[default]
    Home,
    Appraisal,
    Handover,
    Scan,
    Order(Flight),
    Guns,
    Manifest,
    Sign(Ending),
    Report,
    Journal(usize),
}

pub(super) struct Key {
    pub area: Rect,
    pub button: Button,
    label: String,
    color: Color,
}

fn wrap(text: &str, width: usize) -> Vec<String> {
    let mut lines = vec![String::new()];
    for word in text.split_whitespace() {
        let last = lines.last_mut().unwrap();
        if last.is_empty() {
            last.push_str(word);
        } else if last.chars().count() + 1 + word.chars().count() > width {
            lines.push(word.to_owned());
        } else {
            last.push(' ');
            last.push_str(word);
        }
    }
    lines
}

fn paragraph(c: &mut Canvas, y: usize, text: &str, color: Color) {
    for (i, line) in wrap(text, 41).iter().enumerate() {
        c.text(16, y + 13 * i, line, 1, color);
    }
}

fn gun_label(gun: Option<Supply>) -> (&'static str, i64) {
    gun.map_or(("ПМ", 0), Supply::offer)
}

impl Terminal {
    pub(super) fn open_bridge(&mut self) {
        self.from_ship = false;
        self.screen = Screen::Bridge(if self.payroll.book.pending() {
            Deck::Manifest
        } else {
            Deck::Home
        });
    }
    pub fn depart(&mut self) -> Drill {
        let gun = self.gun.take();
        self.payroll
            .depart(self.flight, gun)
            .expect("validated bridge order")
    }
    pub fn arrive(&mut self) {
        self.notice = None;
        self.from_ship = false;
        self.counter = None;
        self.at_hatch = false;
        self.screen = Screen::Dock;
    }

    pub(super) fn bridge_back(&self, page: Deck) -> Screen {
        use Deck::*;
        if self.counter == Some(page)
            || matches!((self.counter, page), (Some(Journal(_)), Journal(_)))
        {
            return Screen::Dock;
        }
        let dest = match page {
            Manifest if self.from_ship => return Screen::Walk,
            Home | Manifest | Appraisal => return Screen::Dock,
            Order(Flight::Ferry | Flight::Tanker | Flight::Relay) => Scan,
            Guns => self.arm_return,
            Sign(_) => Manifest,
            _ => Home,
        };
        if self.from_ship && dest == Home {
            Screen::Walk
        } else {
            Screen::Bridge(dest)
        }
    }
    pub(super) fn bridge_action(&mut self, button: Button) {
        let Screen::Bridge(page) = self.screen else {
            return;
        };
        self.notice = None;
        match button {
            Button::Walk => {
                self.counter = None;
                self.from_ship = true;
                self.screen = Screen::Walk;
            }
            Button::Plan(flight) => {
                self.planned = Some(flight);
                self.screen = Screen::Walk;
            }
            Button::Page(Deck::Home) if self.from_ship => self.screen = Screen::Walk,
            Button::Page(Deck::Home) if self.counter.is_some() => self.arrive(),
            Button::Page(dest) => {
                if dest == Deck::Guns {
                    self.arm_return = page;
                }
                self.screen = Screen::Bridge(dest);
            }
            Button::Arm(gun) => {
                if gun_label(gun).1 > self.payroll.cash {
                    self.notice = Some("НЕ ХВАТАЕТ СРЕДСТВ. ПМ БЕСПЛАТНО.");
                } else {
                    self.gun = gun;
                    self.notice = Some("ВЫБРАНО НА ОДИН РЕЙС. МОЖНО ЗАМЕНИТЬ.");
                }
            }
            Button::Deploy(flight) => {
                self.planned = None;
                self.flight = flight;
                self.campaign = true;
                self.drill_return = Screen::Terminal;
                self.screen = Screen::Drill;
            }
            Button::Decide(choice) => {
                if let Some(mut decision) = self.payroll.decide(choice) {
                    if let Some(r) = self.receipt.take() {
                        decision.expenses = r.expenses;
                        decision.paid += r.paid;
                        decision.gross += r.gross;
                    }
                    self.receipt = Some(decision);
                    self.screen = Screen::Bridge(Deck::Journal(self.payroll.book.done()));
                }
            }
            _ => {}
        }
    }

    pub(super) fn bridge_keys(&self, page: Deck) -> Vec<Key> {
        use Button::{Back, Page};
        use Deck::*;
        let book = &self.payroll.book;
        let mut keys = Vec::new();
        let mut key = |area, button, label: &str, color| {
            keys.push(Key {
                area,
                button,
                label: label.into(),
                color,
            })
        };
        let back = rect(12, 190, 91, 40);
        let done = rect(111, 190, 237, 40);
        match page {
            Appraisal => {
                key(back, Back, "< В ДОК", MUTED);
                if book.pending() {
                    key(done, Page(Manifest), "ОТКРЫТЬ МАНИФЕСТ >", AMBER);
                } else {
                    key(done, Button::Walk, "НА ПТ-6 >", TEAL);
                }
            }
            Home => {
                key(rect(199, 92, 149, 38), Button::Walk, "НА ПТ-6", TEAL);
                if book.ending().is_some() {
                    key(
                        rect(12, 137, 108, 43),
                        Page(Journal(JOBS.len())),
                        "ЭПИЛОГ",
                        AMBER,
                    );
                } else {
                    key(
                        rect(12, 137, 108, 43),
                        Page(if book.done() == 0 {
                            Handover
                        } else {
                            Order(Flight::Story)
                        }),
                        &format!("НАРЯД {:02}", book.done() + 1),
                        AMBER,
                    );
                }
                key(rect(126, 137, 107, 43), Page(Scan), "СКАНЕР", TEAL);
                key(rect(239, 137, 109, 43), Page(Guns), "ОРУЖИЕ", WHITE);
                key(back, Back, "< В ДОК", MUTED);
                key(rect(111, 190, 110, 40), Button::Call, "РАДИО", WHITE);
                key(
                    rect(229, 190, 119, 40),
                    Page(Journal(book.done())),
                    "ЖУРНАЛ",
                    WHITE,
                );
            }
            Handover => {
                key(back, Back, "< РУБКА", MUTED);
                key(rect(110, 190, 106, 40), Button::Call, "РАДИО", TEAL);
                key(
                    rect(223, 190, 125, 40),
                    Page(Order(Flight::Story)),
                    "К НАРЯДУ >",
                    AMBER,
                );
            }
            Scan => {
                for (i, flight) in [Flight::Ferry, Flight::Tanker, Flight::Relay]
                    .into_iter()
                    .enumerate()
                {
                    let o = book.order(flight).unwrap();
                    let kind = ["ПАРОМ", "ТАНКЕР", "УЗЕЛ"][i];
                    let label = format!(
                        "{} {:03}  /  {}  +{}",
                        kind,
                        book.serial(flight),
                        o.name,
                        o.price
                    );
                    key(
                        rect(12, 50 + i * 46, 336, 29),
                        Page(Order(flight)),
                        &label,
                        if i == 0 { TEAL } else { AMBER },
                    );
                }
                key(back, Back, "< РУБКА", MUTED);
                key(done, Page(Guns), "ОРУЖЕЙНАЯ", WHITE);
            }
            Order(flight) => {
                key(back, Back, "< НАЗАД", MUTED);
                key(rect(110, 190, 106, 40), Page(Guns), "ОРУЖИЕ", WHITE);
                key(
                    rect(223, 190, 125, 40),
                    if self.from_ship && !self.at_hatch {
                        Button::Plan(flight)
                    } else {
                        Button::Deploy(flight)
                    },
                    if self.from_ship && !self.at_hatch {
                        "К ШЛЮЗУ >"
                    } else {
                        "ВЫСАДКА >"
                    },
                    AMBER,
                );
            }
            Guns => {
                for (i, item) in [
                    None,
                    Some(Supply::Rifle),
                    Some(Supply::Carbine),
                    Some(Supply::Marksman),
                    Some(Supply::Breaker),
                ]
                .into_iter()
                .enumerate()
                {
                    let (name, price) = gun_label(item);
                    let profile = [
                        "8 / 24   ПИСТОЛЕТ",
                        "30 / 30  АВТОМАТ",
                        "24 / 24  КАРАБИН",
                        "12 / 12  ОДИНОЧНЫЕ",
                        "8 / 16  ВОЛНОЛОМ",
                    ][i];
                    let label = format!(
                        "{} {:5} {:3} КР   {}",
                        if self.gun == item { ">" } else { " " },
                        name,
                        price,
                        profile
                    );
                    key(
                        rect(12, 42 + i * 30, 336, 28),
                        Button::Arm(item),
                        &label,
                        if self.gun == item {
                            AMBER
                        } else if price > self.payroll.cash {
                            MUTED
                        } else {
                            WHITE
                        },
                    );
                }
                key(rect(12, 202, 336, 30), Back, "ГОТОВО  >", TEAL);
            }
            Manifest if book.done() + 1 == JOBS.len() => {
                for (i, e) in Ending::ALL.into_iter().enumerate() {
                    if book.allows(e) {
                        key(
                            rect(12, 78 + i * 39, 336, 35),
                            Page(Sign(e)),
                            e.title(),
                            if i == 0 { AMBER } else { TEAL },
                        );
                    }
                }
            }
            Manifest => {
                let o = &JOBS[book.done()];
                key(
                    rect(12, 144, 336, 38),
                    Button::Decide(Decision::Sell),
                    &format!("СДАТЬ КОМПАНИИ  +{} КР", o.price),
                    AMBER,
                );
                key(
                    rect(12, 190, 336, 40),
                    Button::Decide(Decision::Keep),
                    o.keep,
                    TEAL,
                );
            }
            Sign(e) => {
                key(back, Back, "< НАЗАД", MUTED);
                key(
                    done,
                    Button::Decide(Decision::Sign(e)),
                    "ПОДПИСАТЬ АКТ",
                    AMBER,
                );
            }
            Journal(n) => {
                key(back, Page(Home), "< РУБКА", MUTED);
                if n > 0 {
                    key(rect(111, 190, 64, 40), Page(Journal(n - 1)), "<", WHITE);
                }
                if n < book.done() {
                    key(
                        rect(182, 190, 166, 40),
                        Page(Journal(n + 1)),
                        "СЛЕДУЮЩАЯ >",
                        TEAL,
                    );
                } else if book.ending().is_none() {
                    key(
                        rect(182, 190, 166, 40),
                        Page(Order(Flight::Story)),
                        "НОВЫЙ НАРЯД >",
                        AMBER,
                    );
                } else {
                    key(rect(182, 190, 166, 40), Page(Scan), "СКАНЕР >", TEAL);
                }
            }
            Report => {
                key(back, Page(Home), "< РУБКА", WHITE);
                key(done, Page(Order(self.flight)), "К ЗАКАЗУ  >", AMBER);
            }
        }
        {
            for k in &mut keys {
                if k.label == "< РУБКА" {
                    k.label = if self.from_ship {
                        "< ПАЛУБА"
                    } else if self.counter.is_some() {
                        "< В ДОК"
                    } else {
                        "< ПУЛЬТ"
                    }
                    .into();
                }
            }
        }
        keys
    }

    fn ledger(&self, c: &mut Canvas, y: usize) {
        if let Some(r) = &self.receipt {
            c.text(
                16,
                y,
                &format!(
                    "ГРУЗ +{}  ЗАКУПКА -{}  В ДОЛГ -{}",
                    r.gross, r.expenses, r.paid
                ),
                1,
                TEAL,
            );
        }
    }
    pub(super) fn render_bridge(&self, c: &mut Canvas, page: Deck) {
        use Deck::*;
        let book = &self.payroll.book;
        for y in 0..240 {
            c.fill(rect(0, y, 360, 1), [46 + (y / 5) as u8, 10, 15, 255]);
        }
        c.fill(rect(0, 0, 360, 26), [42, 39, 41, 255]);
        c.fill(rect(0, 25, 360, 1), EDGE);
        c.fill(rect(12, 8, 4, 9), AMBER);
        c.text(
            22,
            9,
            if self.from_ship {
                "ПТ-6 / ПОЛСТАВКИ"
            } else {
                "ДОК 06 / ОЛОВО"
            },
            1,
            AMBER,
        );
        if self.save_error {
            c.text(178, 9, "СБОЙ СОХРАНЕНИЯ", 1, RED);
        } else {
            let cash = format!(
                "{} КР   ДОЛГ {}",
                self.payroll.cash.min(999999),
                self.payroll.debt.min(999999)
            );
            c.text(348 - cash.chars().count() * 8, 9, &cash, 1, TEAL);
        }
        match page {
            Appraisal => self.assessment(c),
            Home => {
                tug(c);
                let (name, price) = gun_label(self.gun);
                c.text(16, 36, &format!("ВОЛК / {} {} КР", name, price), 1, AMBER);
                c.text(
                    16,
                    51,
                    if book.ending().is_some() {
                        "ДЕЛО ЗАКРЫТО / 2186"
                    } else if book.done() == 0 {
                        "17 ИЮЛЯ 2186   03:17"
                    } else {
                        "ОРБИТА ОЛОВА / 2186"
                    },
                    1,
                    MUTED,
                );
                c.text(
                    16,
                    67,
                    if book.ending() == Some(Ending::Freedom) {
                        "ДУША ВЫКУПЛЕНА"
                    } else {
                        "ДУША У АО ПРОДЛЕНИЕ"
                    },
                    1,
                    WHITE,
                );
                c.text(
                    16,
                    82,
                    if self.payroll.meal {
                        "СУП / ОПЛАЧЕН"
                    } else {
                        "ТЕЛО 0  /  СУП 120"
                    },
                    1,
                    WHITE,
                );
                c.text(16, 97, "ГИБЕЛЬ: КОМПЛЕКТ -450", 1, RED);
                c.text(16, 117, &format!("ЛИНИИ {}/6", book.links()), 1, TEAL);
                for (i, (n, _)) in POSTS.iter().enumerate() {
                    c.fill(
                        rect(104 + i * 12, 117, 8, 8),
                        if book.kept(*n) { TEAL } else { EDGE },
                    );
                }
            }
            Handover => {
                c.text(16, 36, "17.07.2186   /   ПЕРЕДАЧА ВАХТЫ", 1, AMBER);
                paragraph(c,55,"ТЫ ВОЛК. ИЩЕШЬ БРОШЕННЫЕ СУДА, СДАЁШЬ ЛОМ. ЗА ПЕРВОЕ ВОСКРЕШЕНИЕ ТЫ ОТДАЛ КОМПАНИИ ДУШУ. ТЕПЕРЬ ТЕБЯ ВСЕГДА ВОЗВРАЩАЮТ НА БУКСИР.",WHITE);
                paragraph(c,115,"АЛЛА: ВОЛК, МНЕ НУЖНА ТВОЯ ПОДПИСЬ. ЧТО НА ПОЛДНЕ НИКОГО НЕТ. СТАРЫЙ АКТ ПОДПИСАН ТВОИМ СУДНОМ. 11 ЛЕТ НАЗАД.",TEAL);
                c.text(16, 171, "АВАНС 240 КР / ПОТЕРЯ КОМПЛЕКТА 450", 1, MUTED);
            }
            Scan => {
                c.text(16, 36, "ТРИ СИГНАЛА / СВОБОДНЫЕ РЕЙСЫ", 1, WHITE);
                for (i, f) in [Flight::Ferry, Flight::Tanker, Flight::Relay]
                    .into_iter()
                    .enumerate()
                {
                    let o = book.order(f).unwrap();
                    let target = ITEMS[o.task.next(0).unwrap().0].name;
                    c.text(
                        18,
                        82 + i * 46,
                        &format!("ЦЕЛЬ {}   ОХРАНА {}   РЕЙС ЗА ЛОМОМ", target, o.guards),
                        1,
                        MUTED,
                    );
                }
            }
            Order(flight) => {
                let job = book.order(flight).unwrap();
                let chapter = match flight {
                    Flight::Story => CHAPTERS[book.done() / 4],
                    Flight::Ferry => "ПАРОМ",
                    Flight::Tanker => "ТАНКЕР",
                    Flight::Relay => "УЗЕЛ",
                };
                c.text(
                    16,
                    36,
                    &format!("{} {:02} / {}", chapter, book.serial(flight), job.name),
                    1,
                    AMBER,
                );
                paragraph(c, 55, job.brief, WHITE);
                c.fill(rect(13, 110, 334, 1), EDGE);
                let (first, read) = job.task.next(0).unwrap();
                let second = job
                    .task
                    .next(1)
                    .map_or_else(String::new, |(i, _)| format!(" > TAKE {}", ITEMS[i].name));
                c.text(
                    16,
                    119,
                    &format!(
                        "РАМКА: {} {}{} > DOCK",
                        if read { "SCAN" } else { "TAKE" },
                        ITEMS[first].name,
                        second
                    ),
                    1,
                    TEAL,
                );
                c.text(
                    16,
                    135,
                    &format!("ОХРАНА {}   /   ПРЕМИЯ {} КР", job.guards, job.price),
                    1,
                    WHITE,
                );
                c.text(16, 151, "ПУНКТИР К ЦЕЛИ / БИРЮЗОВЫЙ ШЛЮЗ", 1, MUTED);
                let (name, price) = gun_label(self.gun);
                c.text(
                    16,
                    169,
                    &format!(
                        "ВЫХОД С {}   ОСТАНЕТСЯ {} КР",
                        name,
                        self.payroll.cash - price
                    ),
                    1,
                    AMBER,
                );
            }
            Guns => {
                c.text(16, 30, "СНАБЖЕНИЕ / СПИСАНИЕ ПРИ ВЫСАДКЕ", 1, AMBER);
                c.text(
                    16,
                    191,
                    self.notice
                        .unwrap_or("ОДНО ОРУЖИЕ НА РЕЙС. ЦЕНА В КРЕДИТАХ."),
                    1,
                    TEAL,
                );
            }
            Manifest if book.done() + 1 == JOBS.len() => {
                c.text(16, 35, "24 / ДО ПРИХОДА СМЕНЫ", 1, AMBER);
                c.text(
                    16,
                    50,
                    &format!("НА ЛИНИИ {}/6. ВЫБЕРИ ИСХОД.", book.links()),
                    1,
                    WHITE,
                );
                c.text(16, 64, "ПОДПИСЬ НА СЛЕДУЮЩЕМ ЭКРАНЕ", 1, MUTED);
                for (i, e) in Ending::ALL.into_iter().enumerate() {
                    if !book.allows(e) {
                        c.text(
                            16,
                            90 + i * 39,
                            [
                                "",
                                "ПОДМЕНА / НУЖНА ХОТЯ БЫ ОДНА ЛИНИЯ",
                                "ПОРТ / НУЖНЫ ВСЕ ШЕСТЬ ЛИНИЙ",
                                "ВЫКУП / НУЖЕН ИСА И ТАЙНА АКТА",
                            ][i],
                            1,
                            MUTED,
                        );
                    }
                }
            }
            Manifest => {
                let o = &JOBS[book.done()];
                c.text(16, 36, &format!("ГРУЗ НА БОРТУ / {}", o.name), 1, AMBER);
                self.ledger(c, 52);
                paragraph(c, 71, o.finding, WHITE);
                c.text(16, 128, "ВТОРОЙ ВАРИАНТ БЕЗ ПРЕМИИ", 1, MUTED);
            }
            Sign(e) => {
                c.text(16, 39, e.title(), 1, AMBER);
                paragraph(c, 62, e.epilogue(), WHITE);
                c.text(16, 134, "РЕШЕНИЕ ОКОНЧАТЕЛЬНОЕ", 1, RED);
                c.text(16, 152, "ПОСЛЕ ФИНАЛА ДОСТУПЕН СКАНЕР", 1, TEAL);
            }
            Report => {
                if let Some(r) = &self.receipt {
                    let (title, body) = if r.lost {
                        ("ВОЗВРАТ / ВАННА ПТ-6","ТЕБЯ ВЕРНУЛИ В ДОК. НОВОЕ ТЕЛО БЕСПЛАТНО. ГРУЗ ПОТЕРЯН. ЗА СНАРЯЖЕНИЕ ЕЩЁ 450 КР ДОЛГА.")
                    } else if r.fulfilled {
                        ("ЗАКАЗ СДАН","ПРЕМИЯ ВКЛЮЧЕНА. БУКСИР ОТПУСТИЛ КОРПУС. СКАНЕР УЖЕ ПОЙМАЛ СЛЕДУЮЩИЙ СИГНАЛ.")
                    } else {
                        ("ДОСРОЧНЫЙ ВОЗВРАТ","ЦЕЛЬ ОСТАЛАСЬ НА ПАЛУБЕ. ОБЫЧНЫЙ ЛОМ ОПЛАЧЕН. МОЖНО ВЕРНУТЬСЯ ЗА ЗАКАЗОМ ИЛИ ВЫБРАТЬ ДРУГОЙ БОРТ.")
                    };
                    c.text(16, 42, title, 1, if r.lost { RED } else { AMBER });
                    paragraph(c, 67, body, WHITE);
                    self.ledger(c, 137);
                }
            }
            Journal(n) => {
                if n == 0 {
                    c.text(16, 37, "ЖУРНАЛ / ПЕРВАЯ ЗАПИСЬ", 1, AMBER);
                    paragraph(c,56,"Я УСТУПИЛ МЕСТО В КАТЕРЕ ДРУГУ. ОН ВЫШЕЛ НА БЕРЕГ. Я ОЧНУЛСЯ НА ЗАВОДЕ. С ТЕХ ПОР КОМПАНИЯ ВЛАДЕЕТ МОЕЙ ДУШОЙ.",WHITE);
                    paragraph(c,118,"БЕРУ НАРЯД У АЛЛЫ ИЛИ ИЩУ СУДА СКАНЕРОМ. ПЛАТЯТ ЗА ТО, ЧТО ДОТАЩУ ДО ШЛЮЗА. ЗА УБИЙСТВА НЕ ПЛАТЯТ.",TEAL);
                } else {
                    let job = &JOBS[n - 1];
                    c.text(16, 37, &format!("{:02} / {}", n, job.name), 1, AMBER);
                    let kept = book.kept(n);
                    let (decision, reply) = if n == JOBS.len() {
                        let e = book.ending().unwrap();
                        (e.title(), e.epilogue())
                    } else {
                        (
                            if kept {
                                job.keep
                            } else {
                                "СДАНО КОМПАНИИ"
                            },
                            job.reply[kept as usize],
                        )
                    };
                    c.text(16, 54, decision, 1, TEAL);
                    paragraph(c, 73, reply, WHITE);
                    for (i, (k, name)) in POSTS.iter().enumerate() {
                        c.text(
                            16 + i * 56,
                            145,
                            name,
                            1,
                            if book.kept(*k) { TEAL } else { MUTED },
                        );
                    }
                    if n == book.done()
                        && self.flight == Flight::Story
                        && self.receipt.as_ref().is_some_and(|r| r.fulfilled)
                    {
                        self.ledger(c, 166);
                    }
                }
            }
        }
        for k in self.bridge_keys(page) {
            let r = k.area;
            let down = self.is_pressed(k.button);
            c.fill(
                r,
                if down {
                    k.color
                } else if k.color == AMBER {
                    DARK_AMBER
                } else {
                    PANEL
                },
            );
            c.outline(
                r,
                if k.color == WHITE || k.color == MUTED {
                    EDGE
                } else {
                    k.color
                },
            );
            let w = k.label.chars().count() * 8;
            c.text(
                r.x + r.w.saturating_sub(w) / 2,
                r.y + (r.h - 8) / 2,
                &k.label,
                1,
                if down { BLACK } else { k.color },
            );
        }
    }
}

// Side elevation in the bridge window, with the missing port module and tow jaws.
fn tug(c: &mut Canvas) {
    c.fill(rect(199, 29, 153, 82), [7, 12, 18, 255]);
    for i in 0..58 {
        c.fill(
            rect(201 + i * 67 % 148, 31 + i * i * 19 % 77, 1, 1),
            if i % 5 == 0 { WHITE } else { MUTED },
        );
    }
    for y in 0..66 {
        let dy = y as f32 - 33.;
        let dx = (1089. - dy * dy).sqrt() as usize;
        let color = if y % 17 < 4 {
            [58, 76, 86, 255]
        } else if y % 9 < 2 {
            [40, 61, 73, 255]
        } else {
            [50, 69, 81, 255]
        };
        c.fill(rect(309 - dx, 36 + y, 2 * dx, 1), color);
        c.fill(rect(309 - dx, 36 + y, 2, 1), [105, 145, 149, 255]);
    }
    for i in 0..88 {
        c.fill(rect(263 + i, 89 - i / 3, 1, 2), [134, 122, 95, 255]);
    }
    let steel = [95, 115, 116, 255];
    let hull = [174, 176, 158, 255];
    for (x, y, w, h, ink) in [
        (213, 68, 93, 19, BLACK),
        (217, 70, 83, 14, steel),
        (226, 62, 28, 29, EDGE),
        (229, 64, 23, 22, hull),
        (238, 64, 6, 22, AMBER),
        (252, 65, 32, 23, steel),
        (256, 57, 22, 14, hull),
        (259, 60, 19, 6, BLACK),
        (260, 61, 15, 3, TEAL),
        (262, 45, 2, 13, steel),
        (262, 44, 2, 2, RED),
        (257, 50, 13, 1, MUTED),
        (284, 72, 20, 8, hull),
        (302, 63, 5, 27, steel),
        (307, 63, 12, 4, AMBER),
        (307, 86, 12, 4, AMBER),
        (317, 67, 3, 4, hull),
        (317, 82, 3, 4, hull),
        (215, 64, 11, 11, MUTED),
        (215, 79, 11, 11, MUTED),
        (205, 67, 10, 4, TEAL),
        (210, 82, 5, 4, TEAL),
        (255, 82, 24, 4, EDGE),
        (260, 88, 12, 6, DARK_AMBER),
    ] {
        c.fill(rect(x, y, w, h), ink);
    }
    for i in 0..6 {
        c.fill(rect(254 + i * 5, 74, 3, 4), AMBER);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_briefings_and_replies_fit_the_instrument() {
        for order in JOBS
            .into_iter()
            .chain(Terminal::default().payroll.book.order(Flight::Relay))
        {
            for signal in order.signal {
                assert!(signal.chars().count() <= 22);
            }
            for line in [order.brief, order.finding, order.reply[0], order.reply[1]] {
                assert!(wrap(line, 41).len() <= 4, "{line}");
                for ch in line.chars() {
                    assert!(lettering::glyph(ch).is_some(), "{ch}");
                }
            }
        }
        let t = Terminal::default();
        for page in [
            Deck::Home,
            Deck::Scan,
            Deck::Guns,
            Deck::Order(Flight::Ferry),
            Deck::Order(Flight::Relay),
            Deck::Manifest,
            Deck::Journal(0),
        ] {
            for key in t.bridge_keys(page) {
                assert!(
                    key.label.chars().count() * 8 + 4 <= key.area.w,
                    "{}",
                    key.label
                );
            }
        }
    }
}
