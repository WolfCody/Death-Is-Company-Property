// SPDX-License-Identifier: GPL-3.0-or-later
//! Dock 06 cold store and the telephone tapes.
use super::*;
use crate::Color;
use company_game::night::{Deal, Line, Market, LABELS, REELS};
const INK: Color = [15, 9, 14, 255];
const WINE: Color = [65, 14, 24, 255];
const ICE: Color = [132, 218, 248, 255];
const TALKS: [[&str; 5]; 8] = [
    [
        "ПОЗОВИТЕ МЕНЯ",
        "ЗОЯ   ПОЗОВИТЕ МЕНЯ К ТЕЛЕФОНУ.",
        "ДЖЕК  КОГО ПОЗВАТЬ?",
        "ЗОЯ   МЕНЯ. СИНИЙ ЯЩИК, НОМЕР В КАРМАНЕ.",
        "НИКА  ДЖЕК, ЭТО ПЛЁНКА. ТЕБЯ ОНА НЕ СЛЫШИТ.",
    ],
    [
        "МЕЛОЧЬ ЗА МИНУТУ",
        "ЛЕВ   БЕЗ МОНЕТЫ НЕ СОЕДИНЯЕТ. ДАЙ СВОЮ.",
        "ЗОЯ   МНЕ ЕЁ УЖЕ ДАЛИ. ВМЕСТЕ С БИЛЕТОМ.",
        "НИКА  СЛЫШИШЬ ШТАМП? ВСЕ ЗВОНКИ С ПАРОМА.",
        "      А ПАРОМ ТОГДА ЕЩЁ СТОЯЛ У ЗАВОДА.",
    ],
    [
        "НЕ ВСКРЫВАТЬ",
        "ОТК   СЕРДЦЕ ЗОИ. ПЕЧАТЬ ПРОШЛА УСПЕШНО.",
        "ЛЕВ   ТИХО. ОНА САМА СЕЙЧАС ПОЗВОНИТ.",
        "НИКА  ДАТА ДО АВАРИИ. В ЯЩИКЕ БЫЛ РЕЗЕРВ.",
        "      ЕЁ ГОЛОС ПРИШЁЛ С ДРУГОГО БЕРЕГА.",
    ],
    [
        "БЕЛЫЙ ШУМ",
        "СВЯЗЬ ВЫРУБИ ЛИНИЮ, ПОКА СТРАХОВАЯ СПИТ.",
        "ЛЕВ   СЛУШАЙТЕ ТЕПЕРЬ КОМПРЕССОР.",
        "НИКА  НОМЕРА СПРЯТАНЫ ПОД ГУЛОМ МОТОРА.",
        "      НА КАЖДУЮ КАССЕТУ ПО ОДНОЙ МИНУТЕ.",
    ],
    [
        "ПО ОПИСИ",
        "ВРАЧ  КОМУ ЗВОНИТЬ ПОСЛЕ СМЕРТИ?",
        "ЛЕВ   ВОТ ЭТИМ. ОНИ ЗА НЕЁ УЖЕ ЗАПЛАТИЛИ.",
        "ВРАЧ  ЕСЛИ ПОЗВОНИШЬ, ПРИДЁТСЯ ПЛАТИТЬ СНОВА.",
        "НИКА  И СНОВА ДЕНЬГИ ПОЛУЧИТ ПРОДЛЕНИЕ.",
    ],
    [
        "СИНИЙ КАРМАН",
        "ЛЕВ   КРУГЛОВА ЗОЯ. МАМ?",
        "ЗОЯ   ЛЁВ, СУПА ОДНА БАНКА. РАЗБАВЬ ВОДОЙ.",
        "      ЕСЛИ НАС СТАНЕТ ДВОЕ, НАМ ХВАТИТ.",
        "ЛЕВ   Я ТЕБЕ СВОЙ НОМЕР НА РУБАШКУ НАШЬЮ.",
    ],
    [
        "НОЛЬ ЗА СОЕДИНЕНИЕ",
        "ДЖЕК  ЭТОТ ЗВУК Я СЛЫШУ КАЖДЫЙ РАЗ В ВАННЕ.",
        "НИКА  ПРИНТЕР ПЕЧАТАЕТ ТВОЮ КАРТОЧКУ.",
        "ДЖЕК  А У МЕНЯ КТО ЗАПИСАН В БЛИЗКИХ?",
        "НИКА  АО ПРОДЛЕНИЕ. С САМОГО ПЕРВОГО РАЗА.",
    ],
    [
        "ВТОРОЙ ГУДОК",
        "ЗОЯ   ЕСЛИ МЕНЯ НЕТ ДОМА, НАБЕРИ НОЛЬ ДВА.",
        "НИКА  НАБИРАЮ. ДЖЕК, У ТЕБЯ КТО-ТО ЕСТЬ?",
        "ДЖЕК  НЕТ. ТРУБКА ЗВОНИТ У ВТОРОЙ КОЙКИ.",
        "      КТО ВСЕ ЭТИ ГОДЫ ПЛАТИЛ ЗА ЛИНИЮ?",
    ],
];
#[derive(Clone, Copy, PartialEq, Eq)]
enum Key {
    Back,
    Tab,
    Slot(usize),
    Trade(Deal),
    Prev,
    Next,
    Choose,
    Sign(Line),
}
#[derive(Default)]
pub(super) struct Board {
    slot: usize,
    tape: Option<usize>,
    ending: bool,
    press: Option<(i32, Key)>,
    confirm: Option<Key>,
    note: Option<String>,
}
const HOME: Rect = rect(10, 7, 85, 29);
const TAB: Rect = rect(337, 7, 133, 29);
fn bin(i: usize) -> Rect {
    rect(11, 49 + i * 34, 213, 30)
}
fn action(i: usize) -> Rect {
    rect(11 + 155 * i, 174, 148, 34)
}
const DEALS: [Deal; 3] = [Deal::Exchange, Deal::Clinic, Deal::Strip];
const LINES: [Line; 3] = [Line::Public, Line::Sold, Line::Cabin];
impl Board {
    pub fn new(m: &Market) -> Self {
        Self {
            slot: m.stock.iter().position(Option::is_some).unwrap_or(0),
            ..Default::default()
        }
    }
    pub fn cancel(&mut self) {
        self.press = None;
        self.confirm = None;
    }
    fn hit(&self, p: [f32; 2]) -> Option<Key> {
        let has = |r: Rect| {
            (r.x as f32..(r.x + r.w) as f32).contains(&p[0])
                && (r.y as f32..(r.y + r.h) as f32).contains(&p[1])
        };
        if has(HOME) {
            return Some(Key::Back);
        }
        if has(TAB) {
            return Some(Key::Tab);
        }
        for i in 0..3 {
            if self.tape.is_none() && has(bin(i)) {
                return Some(Key::Slot(i));
            }
            if has(action(i)) {
                return Some(if self.ending {
                    Key::Sign(LINES[i])
                } else if self.tape.is_some() {
                    [Key::Prev, Key::Choose, Key::Next][i]
                } else {
                    Key::Trade(DEALS[i])
                });
            }
        }
        None
    }
    pub fn down(&mut self, id: i32, p: [f32; 2]) {
        if let Some(k) = self.hit(p) {
            self.press.get_or_insert((id, k));
        }
    }
    pub fn up(&mut self, t: &mut Terminal, id: i32, p: [f32; 2]) {
        let Some((_, k)) = self.press.filter(|(finger, _)| *finger == id) else {
            return;
        };
        self.press = None;
        if self.hit(p) != Some(k) {
            self.confirm = None;
            return;
        }
        let confirmed = self.confirm.take() == Some(k);
        let m = &t.payroll.market;
        self.note = None;
        match k {
            Key::Back if self.ending => self.ending = false,
            Key::Back => {
                t.back();
            }
            Key::Tab => {
                self.tape = if self.tape.is_none() {
                    Some(m.calls.saturating_sub(1) as usize)
                } else {
                    None
                };
                self.ending = false;
            }
            Key::Slot(i) => self.slot = i,
            Key::Trade(deal) if m.payout(self.slot, deal).is_some() => {
                if !confirmed {
                    self.confirm = Some(k);
                    return;
                }
                if let Some((gross, paid)) = t.payroll.trade(self.slot, deal) {
                    self.note = Some(if gross == 0 {
                        "БАТАРЕЯ ДРОНА  +20 ЗАРЯДА".into()
                    } else if deal == Deal::Clinic && t.payroll.market.helped.is_multiple_of(2) {
                        format!(
                            "+{} КР / В ДОЛГ {} / ТАЛОН НА СУП В КАМБУЗЕ",
                            gross - paid,
                            paid
                        )
                    } else {
                        format!(
                            "ВЫПЛАТА {} КР    В ДОЛГ {}    НА СЧЁТ +{}",
                            gross,
                            paid,
                            gross - paid
                        )
                    });
                    self.slot = t
                        .payroll
                        .market
                        .stock
                        .iter()
                        .position(Option::is_some)
                        .unwrap_or(0);
                }
            }
            Key::Prev => self.tape = self.tape.map(|i| i.saturating_sub(1)),
            Key::Next => {
                self.tape = self
                    .tape
                    .map(|i| (i + 1).min(m.calls.saturating_sub(1) as usize))
            }
            Key::Choose if m.calls == REELS => self.ending = true,
            Key::Sign(line) if m.can_sign(line) => {
                if confirmed {
                    t.payroll.connect(line);
                } else {
                    self.confirm = Some(k);
                }
            }
            _ => (),
        }
    }
    fn key(&self, p: &mut Paint<'_>, r: Rect, k: Key, label: &str, ink: Color) {
        let held = self.press.is_some_and(|(_, v)| v == k);
        let label = if self.confirm == Some(k) {
            "ПОДТВЕРДИТЬ >"
        } else {
            label
        };
        p.dim(r, if held { ink } else { INK }, 244);
        p.fill(rect(r.x, r.y, r.w, 2), ink);
        p.text(
            r.x + r.w.saturating_sub(label.chars().count() * 8) / 2,
            r.y + r.h / 2 - 4,
            label,
            if held { INK } else { ink },
        );
    }
    pub fn overlay(&self, t: &Terminal, p: &mut Paint<'_>) {
        let m = &t.payroll.market;
        p.dim(rect(0, 0, 480, 216), WINE, 232);
        p.dim(rect(0, 0, 480, 41), INK, 203);
        self.key(
            p,
            HOME,
            Key::Back,
            if self.ending {
                "< НАЗАД"
            } else {
                "< ДОК"
            },
            TEAL,
        );
        p.text(109, 9, "06 / ХОЛОДНАЯ БИРЖА", WHITE);
        p.text(
            109,
            24,
            &format!(
                "{} КР   ДОЛГ {}",
                t.payroll.cash.min(999999),
                t.payroll.debt.min(999999)
            ),
            AMBER,
        );
        let counter = format!("ЗВОНКИ  {} / 8", m.calls);
        self.key(
            p,
            TAB,
            Key::Tab,
            if self.tape.is_some() {
                "БИРЖА"
            } else {
                &counter
            },
            AMBER,
        );
        if let Some(i) = self.tape {
            self.journal(p, m, i);
            return;
        }
        for (i, slot) in m.stock.iter().enumerate() {
            let r = bin(i);
            let selected = self.slot == i;
            p.dim(r, if selected { [21, 69, 76, 255] } else { INK }, 210);
            p.fill(rect(r.x, r.y, 3, r.h), if selected { TEAL } else { MUTED });
            let label = slot.map_or_else(
                || "СВОБОДНО".into(),
                |s| format!("{:<8} {:3}%", s.name(), s.quality),
            );
            p.text(
                r.x + 11,
                r.y + 11,
                &format!("0{}   {}", i + 1, label),
                if selected { WHITE } else { MUTED },
            );
        }
        p.dim(rect(233, 49, 237, 98), INK, 211);
        p.text(243, 55, "КЛИНИКА 55% / 2 ЗА СУП", ICE);
        p.text(
            243,
            70,
            &format!("СЕЙЧАС   {}", LABELS[m.ask(false)]),
            WHITE,
        );
        p.text(243, 84, &format!("ДАЛЬШЕ   {}", LABELS[m.ask(true)]), AMBER);
        p.text(
            243,
            100,
            &format!("ПОМОЩЬ {}    БАТАРЕЯ {}", m.helped, 100 + 20 * m.cells),
            TEAL,
        );
        p.text(243, 116, "КУРС  СЕРДЦЕ ЛЁГКОЕ ПОЧКА", MUTED);
        p.text(
            243,
            130,
            &format!(
                "КР     {:>3}    {:>3}   {:>3}",
                m.bid(0),
                m.bid(1),
                m.bid(2)
            ),
            WHITE,
        );
        let hint = if m.stock.iter().all(Option::is_none) {
            "ПТ-6 > В ПОЯС > К ПАРОМУ > ДРОН > КАССЕТА"
        } else if m.cells >= 3 {
            "ЗА РЕЙС -12 К КАЧЕСТВУ. БАТАРЕЯ УСИЛЕНА."
        } else {
            "ЗА РЕЙС -12 К КАЧЕСТВУ. РАЗБОР УСИЛИТ БАТАРЕЮ."
        };
        p.text(15, 155, self.note.as_deref().unwrap_or(hint), WHITE);
        for (i, deal) in DEALS.into_iter().enumerate() {
            let label = ["ПРОДАТЬ", "КЛИНИКА", "РАЗБОР"][i];
            let bid = m.payout(self.slot, deal);
            let msg = match bid {
                Some(0) => "РАЗБОР  +20".into(),
                Some(n) => format!("{label} {n} КР"),
                None => format!("{label}  -"),
            };
            self.key(
                p,
                action(i),
                Key::Trade(deal),
                &msg,
                if bid.is_some() {
                    [AMBER, TEAL, ICE][i]
                } else {
                    MUTED
                },
            );
        }
    }
    fn journal(&self, p: &mut Paint<'_>, m: &Market, i: usize) {
        p.dim(rect(11, 48, 458, 115), INK, 191);
        if self.ending {
            let rows = match m.line {
                Line::Pending => [
                    "КОМУ ОСТАВИТЬ НОМЕР?",
                    "ЛЮДЯМ / ПОМОГИ ДВУМ. КЛИНИКА ПЛАТИТ 155 КР.",
                    "ПРОДАТЬ / СРАЗУ 600 КР. БИРЖА ПОДНИМЕТ КУРС.",
                    "НА БОРТ / СВЯЗИСТЫ УБЕРУТ ПОМЕХИ НА 45%.",
                    "ПОДПИСЬ НЕОБРАТИМА.",
                ],
                Line::Public => [
                    "ЛИНИЯ ОТКРЫТА",
                    "ПЕРВЫЙ ЗВОНОК ПРИНЯЛИ В ПИТОМНИКЕ.",
                    "ОН ХОТЕЛ ЗНАТЬ, СТАРЫМ ЛИ СТАЛ ЕГО ПЁС.",
                    "ТАМ ПОДНЕСЛИ ТРУБКУ К САМОЙ МИСКЕ.",
                    "КЛИНИКА ПЛАТИТ 155 КР ЗА ЗАКАЗ.",
                ],
                Line::Sold => [
                    "СПИСОК ПРОДАН",
                    "АВТОМАТ   ВЫ БЛИЖАЙШИЙ РОДСТВЕННИК ДЖЕКА.",
                    "ДЖЕК      ЭТО Я.",
                    "АВТОМАТ   ТОГДА ПРИМИТЕ НАШИ СОБОЛЕЗНОВАНИЯ.",
                    "600 КР НАЧИСЛЕНЫ. КУРС БИРЖИ +25.",
                ],
                Line::Cabin => [
                    "У ВТОРОЙ КОЙКИ",
                    "ДЖЕК ОСТАВЛЯЕТ СЕБЕ ПЕРВОЕ СООБЩЕНИЕ.",
                    "ЭТО Я. ТЫ ДОБРАЛСЯ. ПОПЕЙ ВОДЫ.",
                    "НА ДРУГОМ КОНЦЕ ПРОСТО ДЫШАТ.",
                    "ПОМЕХИ В ДВИЖЕНИИ НАРАСТАЮТ МЕДЛЕННЕЕ.",
                ],
            };
            lines(p, rows);
            if m.line == Line::Pending {
                for (j, line) in LINES.into_iter().enumerate() {
                    self.key(
                        p,
                        action(j),
                        Key::Sign(line),
                        ["ЛЮДЯМ", "ПРОДАТЬ", "НА БОРТ"][j],
                        if m.can_sign(line) {
                            [TEAL, AMBER, ICE][j]
                        } else {
                            MUTED
                        },
                    );
                }
            }
            return;
        }
        if m.calls == 0 {
            lines(
                p,
                [
                    "КОМУ ЗВОНИТЬ ПОСЛЕ СМЕРТИ",
                    "НИКА  ДЖЕК, В ХОЛОДИЛЬНИКЕ ЗВОНИТ ТЕЛЕФОН.",
                    "      Я УЖЕ ДВАЖДЫ СНИМАЛА ТРУБКУ У СЕБЯ.",
                    "      А СЛЫШУ ЭТО С ПАРОМА. ОТПРАВЬ ДРОН.",
                    "      ЗА КАССЕТАМИ ЕСТЬ ЖЁЛТЫЙ АППАРАТ.",
                ],
            );
        } else {
            lines(p, TALKS[i]);
        }
        self.key(
            p,
            action(0),
            Key::Prev,
            "< РАНЬШЕ",
            if i > 0 { TEAL } else { MUTED },
        );
        self.key(
            p,
            action(1),
            Key::Choose,
            &format!("ЛИНИЯ {} / 8", m.calls),
            if m.calls == REELS { AMBER } else { MUTED },
        );
        self.key(
            p,
            action(2),
            Key::Next,
            "ДАЛЬШЕ >",
            if i + 1 < usize::from(m.calls) {
                TEAL
            } else {
                MUTED
            },
        );
    }
}
fn lines(p: &mut Paint<'_>, rows: [&str; 5]) {
    for (j, row) in rows.iter().enumerate() {
        p.text(21, 58 + j * 21, row, if j == 0 { AMBER } else { WHITE });
    }
}
