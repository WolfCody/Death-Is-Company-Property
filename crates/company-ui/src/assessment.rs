// SPDX-License-Identifier: GPL-3.0-or-later
//! The clerk reads the closed receipt. Opening the ledger never settles a flight.
use super::*;
use company_game::{
    belt::{price, CONTACTS},
    drill::shift::ITEMS,
    story::JOBS,
};

const NAMES: [&str; ITEMS.len()] = ["ОБМОТКА", "ЗАМОК", "МОТОР", "КОНСЕРВЫ", "РЕЛЕ"];

impl Terminal {
    pub(super) fn greeting(&self) -> [String; 2] {
        let book = &self.payroll.book;
        if book.pending() {
            let job = &JOBS[book.done()];
            return [
                "С ВОЗВРАЩЕНИЕМ, ДЖЕК.".into(),
                format!("ПОДПИШИ АКТ {:02} / {} КР", book.done() + 1, job.price),
            ];
        }
        let f = &self.payroll.freight;
        if self.payroll.last.is_some() && f.intake[6..].iter().any(|&n| n > 0) && f.total() > 0 {
            return [
                "ДЖЕК, ОБШИВКУ ПРИНЯЛА.".into(),
                "ЦЕНЫ В КАРГО > ТРЮМ".into(),
            ];
        }
        if f.incoming() != 0 && f.total() != 0 {
            return [
                "ДЖЕК, ГРУЗ НА СКЛАДЕ.".into(),
                format!("КАРГО / {} ШТ НА ПРОДАЖУ", f.total().min(9999)),
            ];
        }
        if let Some(ticket) = self.payroll.belt.ticket {
            if self.payroll.freight.intake[6..].iter().any(|&n| n > 0) {
                return ["ПАРТИЯ УЖЕ ОФОРМЛЕНА.".into(), "СКЛАД ПУСТ, ДЖЕК.".into()];
            }
            let line = if self.payroll.belt.ready() {
                "ДЖЕК, АКТ У ШТУРВАЛА."
            } else if self.payroll.market.stock.iter().any(Option::is_some) {
                "КАССЕТЫ ЖДУТ НА БИРЖЕ."
            } else if ticket.gross() == 0 && self.payroll.market.calls > 0 {
                "НА БИРЖЕ ЕСТЬ ЗАПИСИ."
            } else if ticket.gross() == 0 {
                "ВЕРНУЛСЯ ПУСТОЙ, ДЖЕК."
            } else if ticket.cargo[3] > 0 {
                "С ПАРОМА? ЕСТЬ ЗАПИСЬ."
            } else {
                "ДЖЕК, ВЗВЕСИЛА ГРУЗ."
            };
            return [
                line.into(),
                format!(
                    "ГРУЗ {} / ТЕБЕ {} КР",
                    ticket.gross(),
                    ticket.gross() - ticket.paid
                ),
            ];
        }
        let Some(r) = self.payroll.last else {
            return [
                "ПРИВЕТ, ДЖЕК! Я НИКА.".into(),
                "ПТ-6 ПРЯМО. ПУЛЬТ СПРАВА.".into(),
            ];
        };
        let line = if r.lost && self.payroll.armory().licensed() {
            "НОВОЕ ТЕЛО. ДОПУСК ТОТ ЖЕ"
        } else if r.ore {
            "ДЖЕК, КЕРН СТУЧИТ."
        } else if r.live_seal {
            "ДЖЕК, ДАТА ЗАВТРАШНЯЯ."
        } else if r.lost {
            "СНОВА ЖИВ. ГРУЗ ПОТЕРЯН."
        } else if r.trophies > 0 {
            "ПО 180 КР ЗА СТВОЛ."
        } else if r.bag == 8 && r.premium == 0 {
            "СУП ЗА 60. У НАС ПО 120."
        } else if r.gross() == 0 && r.expenses == 0 {
            "ДЖЕК, ПУСТО. ЗАТО ТЫ ЦЕЛ."
        } else if r.paid > 0 {
            "ЧАСТЬ В ДОЛГ, ДЖЕК."
        } else if r.gross() > r.expenses {
            "ДЖЕК, РЕЙС ОКУПИЛСЯ!"
        } else {
            "СНАРЯЖЕНИЕ СЪЕЛО ВСЁ."
        };
        [
            line.into(),
            if r.lost {
                "КОМПЛЕКТ В ДОЛГ / 450 КР".into()
            } else {
                format!("ГРУЗ {} / ТЕБЕ {} КР", r.gross(), r.gross() - r.paid)
            },
        ]
    }

    pub(super) fn assessment(&self, c: &mut Canvas) {
        c.text(16, 34, "НИКА  /  ПРИЁМКА ГРУЗА", 1, AMBER);
        let [a, b] = self.greeting();
        c.text(16, 48, &a, 1, WHITE);
        c.text(16, 60, &b, 1, WHITE);
        let book = &self.payroll.book;
        if let Some(ticket) = self.payroll.belt.ticket {
            for (i, count) in ticket.cargo.into_iter().enumerate() {
                let name = if i == 3 {
                    "УТИЛЬ"
                } else {
                    CONTACTS[i].name
                };
                let unit = price(i, ticket.union);
                c.text(
                    16,
                    74 + 11 * i,
                    &format!(
                        "{name:<9} {count} X {unit:>3}         {:>4} КР",
                        i64::from(count) * unit
                    ),
                    1,
                    if count == 0 { MUTED } else { WHITE },
                );
            }
            c.text(
                16,
                119,
                &if self.payroll.freight.intake[6..].iter().any(|n| *n > 0) {
                    format!("ОЦЕНКА {} КР / ПРОДАЖА В КАРГО", ticket.gross())
                } else {
                    format!(
                        "В ДОЛГ {} КР / НА СЧЁТ +{} КР",
                        ticket.paid,
                        ticket.gross() - ticket.paid
                    )
                },
                1,
                AMBER,
            );
            c.fill(rect(16, 130, 328, 1), EDGE);
            let findings = [
                "ЖЕЛЕЗО / КЛЕЙМО ВЛ. ШЕСТАЯ СМЕНА.",
                "ЛЁД / ВНУТРИ СЛЫШНО ЧЬЁ-ТО ДЫХАНИЕ.",
                "КОБАЛЬТ / НЕ СНИМАЙ НОГУ С ВЕСОВ.",
                "ПАРОМ / ВАРЯ ЛАПИНА. ЧИСЛИТСЯ ТАРОЙ.",
            ];
            for (i, line) in findings.iter().enumerate() {
                let y = 134 + 12 * i;
                if self.payroll.belt.clues & (1 << i) != 0 {
                    c.text(16, y, line, 1, TEAL);
                } else {
                    c.text(
                        16,
                        y,
                        &format!("{} / НУЖЕН ОБРАЗЕЦ", CONTACTS[i].name),
                        1,
                        MUTED,
                    );
                }
            }
            return;
        }
        let mut y = 76;
        let mut row = |title: &str, value: i64| {
            c.text(16, y, title, 1, WHITE);
            c.text(252, y, &format!("{value:>6} КР"), 1, AMBER);
            y += 11;
        };
        if let Some(r) = self.payroll.last {
            for i in r.items() {
                row(
                    if i == 4 && r.ore {
                        "РУДНЫЙ КЕРН"
                    } else {
                        NAMES[i]
                    },
                    ITEMS[i].price,
                );
            }
            if r.trophies > 0 {
                row(
                    &format!("ОРУЖИЕ  {} X 180", r.trophies),
                    i64::from(r.trophies) * 180,
                );
            }
            if r.premium > 0 {
                row("ВЫПЛАТА ПО ЗАКАЗУ", r.premium);
            }
            if r.live_seal {
                row("ПЕЧАТЬ АРХИВА", company_game::story::LIVE_BONUS);
            }
            if r.lost {
                row("НОВЫЙ ДОЛГ", 450);
            }
            if self.payroll.freight.incoming() > 0 {
                c.text(
                    16,
                    y,
                    &format!(
                        "В КАРГО +{} ШТ / ОТДЕЛЬНАЯ ПРОДАЖА",
                        self.payroll.freight.incoming()
                    ),
                    1,
                    TEAL,
                );
                y += 11;
            }
            let intake = &self.payroll.freight.intake;
            if intake[6..].iter().any(|&n| n > 0) {
                let lots = (6..10)
                    .filter(|&i| intake[i] > 0)
                    .map(|i| {
                        format!(
                            "{} X{}",
                            company_game::drill::shift::freight::GOODS[i],
                            intake[i]
                        )
                    })
                    .collect::<Vec<_>>();
                c.text(16, y, &format!("ВКД / {}", lots.join("   ")), 1, TEAL);
                y += 11;
            }
            if book.pending() {
                let order = &JOBS[book.done()];
                let goods = (0..2)
                    .filter_map(|step| order.task.next(step))
                    .filter(|(_, scan)| !scan)
                    .map(|(i, _)| NAMES[i])
                    .collect::<Vec<_>>()
                    .join(" + ");
                c.text(16, y, &format!("ДО ПОДПИСИ / {goods}"), 1, TEAL);
            }
            c.fill(rect(16, 154, 328, 1), EDGE);
            c.text(
                16,
                159,
                &format!("СНАРЯЖЕНИЕ {} КР / В ДОЛГ {} КР", r.expenses, r.paid),
                1,
                MUTED,
            );
            c.text(
                16,
                172,
                &format!("ИТОГ РЕЙСА {:+} КР", r.gross() - r.paid - r.expenses),
                1,
                TEAL,
            );
        } else if book.pending() {
            c.text(16, 89, JOBS[book.done()].name, 1, TEAL);
            c.text(16, 111, "СТАРЫЙ АКТ / СОСТАВ ГРУЗА НЕ ЗАПИСАН", 1, MUTED);
        } else {
            c.text(16, 85, "ВОТ МОИ ЦЕНЫ ЗА ШТУКУ", 1, TEAL);
            for (i, item) in ITEMS.iter().enumerate() {
                c.text(
                    16,
                    103 + i * 13,
                    &format!("{:<14} {:>4} КР", NAMES[i], item.price),
                    1,
                    WHITE,
                );
            }
            c.text(16, 169, "ТРОФЕЙНОЕ ОРУЖИЕ / 180 КР", 1, AMBER);
        }
    }
}
