// SPDX-License-Identifier: GPL-3.0-or-later
//! Dock 06 bonded cargo counter. A displayed quote is also the commit token.
use super::*;
use company_game::drill::shift::freight::{
    Order as Parcel, CUSTOMERS, GOODS, MAX_RESERVES, RESERVE_COST,
};
use Button::{Back, Page};
use Deck::{Cargo, Lot, Sent, Ship};

pub(super) fn origin(order: Parcel) -> Deck {
    match order {
        Parcel::Lot { item, .. } | Parcel::Recycle(item) => Lot(item),
        _ => Cargo(0),
    }
}

impl Terminal {
    pub(super) fn cargo_keys(&self, page: Deck, mut key: impl FnMut(Rect, Button, &str, Color)) {
        let p = &self.payroll;
        let f = &p.freight;
        let back = rect(12, 190, 88, 40);
        let quote = |o| p.waybill(o).map(|q| Page(Ship(q)));
        match page {
            Cargo(n) => {
                for j in 0..5 {
                    let i = n * 5 + j;
                    let count = f.count(i);
                    let bid = p.bid(i, 0).unwrap();
                    let name = GOODS[i];
                    key(
                        rect(12, 49 + j * 27, 180, 25),
                        Page(Lot(i)),
                        &format!("{name:<8} {:>4}  {bid:>3} >", count.min(9999)),
                        if count > 0 { WHITE } else { MUTED },
                    );
                }
                if let Some(b) = quote(Parcel::Rush) {
                    key(rect(202, 85, 146, 30), b, "СРОЧНО  +100 >", AMBER);
                }
                if let Some(b) = quote(Parcel::Buy) {
                    key(
                        rect(202, 152, 146, 29),
                        b,
                        &format!("БАЛЛОН {RESERVE_COST} КР >"),
                        TEAL,
                    );
                }
                key(back, Back, "< В ДОК", MUTED);
                key(
                    rect(106, 190, 100, 40),
                    Page(Cargo(1 - n)),
                    if n == 0 {
                        "ТРЮМ >"
                    } else {
                        "< ДЕТАЛИ"
                    },
                    TEAL,
                );
                if let Some(b) = quote(Parcel::Clear) {
                    key(rect(212, 190, 136, 40), b, "СДАТЬ ВСЁ >", AMBER);
                }
            }
            Lot(i) => {
                let best = (0..3).filter_map(|b| p.bid(i, b)).max();
                for (b, name) in CUSTOMERS.iter().enumerate() {
                    let price = p.bid(i, b).unwrap();
                    if let Some(btn) = quote(Parcel::Lot { item: i, buyer: b }) {
                        key(
                            rect(12, 66 + 40 * b, 218, 36),
                            btn,
                            &format!("{name:<8} {price:>4} КР/ШТ  >"),
                            if Some(price) == best { AMBER } else { WHITE },
                        );
                    }
                }
                if let Some(btn) = quote(Parcel::Recycle(i)) {
                    key(rect(237, 139, 111, 43), btn, "В БАЛЛОН >", TEAL);
                }
                key(back, Back, "< СКЛАД", MUTED);
            }
            Ship(q) => {
                key(back, Back, "< ОТМЕНА", MUTED);
                key(
                    rect(110, 190, 238, 40),
                    Button::Authorize(q),
                    "ПОДПИСАТЬ НАКЛАДНУЮ >",
                    AMBER,
                );
            }
            Sent(_) => {
                key(back, Page(Deck::Home), "< В ДОК", MUTED);
                key(
                    rect(110, 190, 238, 40),
                    Page(Cargo(0)),
                    "ВЕРНУТЬСЯ НА СКЛАД >",
                    TEAL,
                );
            }
            _ => unreachable!(),
        }
    }
    pub(super) fn cargo_draw(&self, c: &mut Canvas, page: Deck) {
        let p = &self.payroll;
        let f = &p.freight;
        match page {
            Cargo(n) => {
                c.text(
                    14,
                    34,
                    if n == 0 {
                        "ДЕТАЛИ    ШТ   КР/ШТ"
                    } else {
                        "ТРЮМ      ШТ   КР/ШТ"
                    },
                    1,
                    AMBER,
                );
                c.fill(rect(196, 32, 1, 150), EDGE);
                c.text(203, 34, &format!("КАРГО / РАНГ {}", f.rank()), 1, TEAL);
                for j in 0..5 {
                    c.fill(
                        rect(203 + j * 29, 46, 26, 3),
                        if (j as u32) < f.orders { TEAL } else { EDGE },
                    );
                }
                if let Some(i) = f.rush() {
                    c.text(204, 58, "ЗАЯВКА / 1 ШТ", 1, MUTED);
                    c.text(204, 71, GOODS[i], 1, WHITE);
                } else {
                    c.text(204, 62, "ЗАЯВОК НЕТ", 1, WHITE);
                    c.text(204, 79, "ПРИВЕЗИ ДОБЫЧУ", 1, MUTED);
                    c.text(204, 96, "СО СТАНЦИИ", 1, MUTED);
                }
                c.fill(rect(203, 120, 144, 1), EDGE);
                c.text(
                    204,
                    127,
                    &format!("О2  {}/{}   +45 С", f.cylinders, MAX_RESERVES),
                    1,
                    TEAL,
                );
                c.text(
                    204,
                    140,
                    &format!("РАНГ ДАЁТ +{} С", f.bonus_seconds()),
                    1,
                    MUTED,
                );
                if f.cylinders >= MAX_RESERVES || p.cash < RESERVE_COST {
                    c.text(
                        204,
                        162,
                        if f.cylinders >= MAX_RESERVES {
                            "ЗАПАС ПОЛОН"
                        } else {
                            "НУЖНО 75 КР"
                        },
                        1,
                        AMBER,
                    );
                }
                if f.total() == 0 {
                    c.text(225, 206, "СКЛАД ПУСТ", 1, MUTED);
                }
            }
            Lot(i) => {
                c.text(
                    15,
                    34,
                    &format!("КАРГО  /  {}    {} ШТ", GOODS[i], f.count(i)),
                    1,
                    AMBER,
                );
                c.text(15, 49, "СТАВКИ ДО СЛЕДУЮЩЕЙ ПОСТАВКИ", 1, MUTED);
                if f.count(i) == 0 {
                    for (b, name) in CUSTOMERS.iter().enumerate() {
                        c.text(
                            16,
                            80 + 40 * b,
                            &format!("{name:<8} {:>4} КР/ШТ", p.bid(i, b).unwrap()),
                            1,
                            MUTED,
                        );
                    }
                }
                crate_mark(c, 243, 68, TEAL);
                if matches!(i, 0 | 6 | 7) {
                    c.text(238, 111, "ОБМЕН 1 ШТ", 1, WHITE);
                    c.text(238, 125, "НА О2 +45 С", 1, TEAL);
                }
                c.text(
                    111,
                    205,
                    if f.count(i) == 0 {
                        "ЭТОГО ГРУЗА ПОКА НЕТ"
                    } else {
                        "ЦЕЛИКОМ / ЛУЧШАЯ ЦЕНА ЗОЛОТОМ"
                    },
                    1,
                    AMBER,
                );
            }
            Ship(q) | Sent(q) => {
                let signed = matches!(page, Sent(_));
                let ink = if signed { TEAL } else { AMBER };
                let what = match q.order {
                    Parcel::Rush => format!("{} / СРОЧНО +100 КР", GOODS[q.first_item().unwrap()]),
                    Parcel::Clear => "ВЕСЬ СКЛАД ПО ЦЕНЕ ДОКА".to_owned(),
                    Parcel::Lot { item, buyer } => {
                        format!("{} > {}", GOODS[item], CUSTOMERS[buyer])
                    }
                    Parcel::Buy => "ПОКУПКА БАЛЛОНА / +45 С".to_owned(),
                    Parcel::Recycle(i) => format!("{} > БАЛЛОН / +45 С", GOODS[i]),
                };
                c.text(
                    16,
                    36,
                    if signed {
                        "КАРГО 06 / НАКЛАДНАЯ ЗАКРЫТА"
                    } else {
                        "КАРГО 06 / ПРОВЕРЬ НАКЛАДНУЮ"
                    },
                    1,
                    ink,
                );
                c.fill(rect(12, 51, 336, 128), PANEL);
                c.outline(rect(12, 51, 336, 128), EDGE);
                c.text(21, 62, &what, 1, WHITE);
                c.fill(rect(21, 77, 317, 1), EDGE);
                for (j, (label, v)) in [
                    ("ГРУЗ / ШТ", q.units as i64),
                    ("СУММА", q.gross),
                    ("В ДОЛГ", q.debt),
                    ("НА СЧЁТ", q.net),
                ]
                .iter()
                .enumerate()
                {
                    c.text(21, 89 + j * 22, label, 1, MUTED);
                    c.text(
                        109,
                        89 + j * 22,
                        &format!("{v:>13}"),
                        1,
                        if j == 3 { ink } else { WHITE },
                    );
                }
                crate_mark(c, 236, 87, ink);
                for j in 0..49 {
                    if (j * 23 + f.batches as usize) % 11 < 6 {
                        c.fill(rect(237 + 2 * j, 134, 1 + j % 2, 15), MUTED);
                    }
                }
                c.text(
                    237,
                    157,
                    if signed {
                        "ОТПРАВЛЕНО"
                    } else {
                        "ЖДЁТ ПОДПИСИ"
                    },
                    1,
                    ink,
                );
            }
            _ => unreachable!(),
        }
    }
}
fn crate_mark(c: &mut Canvas, x: usize, y: usize, ink: Color) {
    c.fill(rect(x, y, 100, 36), [14, 22, 28, 255]);
    c.outline(rect(x, y, 100, 36), ink);
    for dx in [5, 10, 88, 93] {
        c.fill(rect(x + dx, y + 2, 2, 32), EDGE);
    }
    for j in 0..8 {
        c.fill(
            rect(x + 18 + j * 8, y + 5, 5, 3),
            if j % 2 == 0 { ink } else { EDGE },
        );
    }
    c.text(x + 23, y + 15, "ПТ-6/06", 1, ink);
    c.fill(rect(x + 18, y + 28, 61, 2), EDGE);
}
