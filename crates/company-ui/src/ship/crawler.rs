// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use company_game::night::{Station, DOOR, PHONE, RACK, TECH};

pub(super) const ROUTE: Rect = rect(104, 40, 102, 30);
pub(super) const BUS: Rect = rect(265, 40, 102, 30);

impl Helm {
    pub(super) fn flight_keys(&self, p: &mut Paint<'_>, s: &Sortie) {
        let r = &s.recovery;
        if !r.spent {
            self.key(
                p,
                ROUTE,
                Key::Ferry,
                if s.at_ferry() {
                    "ДРОН >"
                } else {
                    "К ПАРОМУ"
                },
                if s.at_ferry() { AMBER } else { ICE },
            );
        } else if let Some(sample) = r.sample {
            p.dim(ROUTE, VOID, 224);
            p.text(109, 45, sample.name(), TEAL);
            p.text(109, 57, &format!("КАЧ {}%", sample.quality), WHITE);
        } else if r.lost || r.tape {
            p.dim(ROUTE, VOID, 224);
            p.text(
                109,
                51,
                if r.lost {
                    "ДРОН / НЕТ"
                } else {
                    "ЗАПИСЬ +"
                },
                if r.lost { RED } else { AMBER },
            );
        }
        if s.target == FERRY || r.sample.is_some() || r.bus != Bus::Drive {
            self.key(p, BUS, Key::Power, r.bus.name(), ICE);
        }
    }
    pub(super) fn feed(&self, p: &mut Paint<'_>, s: &Sortie, d: &Drone) {
        let r = &s.recovery;
        let socket = d.station();
        let (button, hint) = match socket {
            Some(Station::Hatch) if d.tape || d.picked.is_some() => {
                ("НА БОРТ", "ЗАБЕРИ ДРОН И ЛЕТИ К ДОКУ")
            }
            Some(Station::Hatch) => ("НА БОРТ", "ВПЕРЁД / СЛЕВА ЩИТ, СПРАВА ГАЗ"),
            Some(Station::Fuse) if !d.fuse => ("СНЯТЬ", "ВОЗЬМИ ПРЕДОХРАНИТЕЛЬ"),
            Some(Station::Valve) if !d.sealed => ("ПЕРЕКРЫТЬ", "ГАЗ РАЗРЯЖАЕТ БАТАРЕЮ"),
            Some(Station::Gate) if d.fuse => ("ВСТАВИТЬ", "ВОССТАНОВИ ПИТАНИЕ ДВЕРИ"),
            Some(Station::Gate) => ("ЗАКРЫТО", "ВЕРНИСЬ К ЛЕВОМУ ЩИТУ"),
            Some(Station::Pod(_)) if r.storage_full => ("НЕТ МЕСТА", "РАЗГРУЗИ СКЛАД НА БИРЖЕ"),
            Some(Station::Pod(_)) if s.tonnes() == s.vessel.hold() => {
                ("НЕТ МЕСТА", "НУЖНА ОДНА ТОННА В ТРЮМЕ")
            }
            Some(Station::Pod(_)) if d.picked.is_some() => {
                ("НА БОРТУ", "ЗАБЕРИ ЗАПИСЬ ИЛИ ЕДЬ НАЗАД")
            }
            Some(Station::Pod(i)) => (
                if i == 0 {
                    "ВЗЯТЬ А"
                } else {
                    "ВЗЯТЬ Б"
                },
                if d.scanned {
                    "ВЫБОР А / Б  ПОВЕРНИ КАМЕРУ"
                } else {
                    "СКАН ДАСТ СОСТАВ И КАЧЕСТВО"
                },
            ),
            Some(Station::Phone) if !d.tape && !r.all_calls => {
                ("ЗАПИСАТЬ", "ТЕЛЕФОН / ПЕРЕПИШИ ГОЛОС")
            }
            Some(Station::Phone) => ("ГОТОВО", "ВЕРНИСЬ К ШЛЮЗУ"),
            _ if d.y > 12. && !d.tape && !r.all_calls => ("ЕХАТЬ", "ТЕЛЕФОН ПРЯМО ПО КУРСУ"),
            _ if d.tape && d.picked.is_some() => ("ЕХАТЬ", "К ЗЕЛЁНОМУ ШЛЮЗУ"),
            _ if !d.fuse => ("ЕХАТЬ", "К ЛЕВОМУ ЩИТУ / СЕТЬ"),
            _ if !d.open => ("ЕХАТЬ", "К КРАСНОЙ ДВЕРИ ПО ЦЕНТРУ"),
            _ => ("ЕХАТЬ", "А И Б / ЗА НИМИ ТЕЛЕФОН"),
        };
        self.key(p, RETURN, Key::Back, "ПАУЗА", MUTED);
        self.key(p, TARGET, Key::Power, r.bus.name(), ICE);
        self.key(
            p,
            AUTO,
            Key::Scan,
            if d.scanned { "СНЯТО" } else { "СКАН" },
            if d.scanned { MUTED } else { TEAL },
        );
        self.key(
            p,
            HOME,
            Key::Rail,
            if d.returning {
                "СТОП"
            } else {
                "К ШЛЮЗУ"
            },
            TEAL,
        );
        self.key(
            p,
            STOP,
            Key::Detach,
            if self.detach {
                "ТОЧНО?"
            } else {
                "ОТЦЕПИТЬ"
            },
            RED,
        );
        self.key(
            p,
            TOOL,
            Key::Use(socket),
            button,
            if socket.is_some() { AMBER } else { MUTED },
        );
        p.dim(rect(101, 7, 267, 28), VOID, 230);
        p.text(
            107,
            11,
            &format!(
                "ШМЕЛЬ   ЗАРЯД {:03}    ПОМЕХИ {:02}",
                d.charge.ceil() as u16,
                d.noise.min(100.) as u16
            ),
            WHITE,
        );
        for (x, v, ink) in [
            (
                108,
                d.charge / d.capacity,
                if d.charge < 25. { RED } else { TEAL },
            ),
            (240, d.noise / 100., if d.noise > 75. { RED } else { AMBER }),
        ] {
            p.fill(rect(x, 25, 120, 4), PANEL);
            p.fill(rect(x, 25, (v.clamp(0., 1.) * 120.) as usize, 4), ink);
        }
        p.dim(rect(111, 171, 247, 40), VOID, 224);
        let msg = if self.detach {
            "ПОТЕРЯЕШЬ ГРУЗ И ЗАПИСЬ"
        } else if d.shock > 0. {
            "ПРОБОЙ  -22  ВКЛЮЧИ ТИШИНУ"
        } else if d.noise > 80. && r.bus != Bus::Quiet {
            "ПОМЕХИ / ВКЛЮЧИ ТИШИНУ"
        } else if d.returning {
            "ВОЗВРАТ К ШЛЮЗУ"
        } else {
            hint
        };
        p.text(
            235 - msg.chars().count() * 4,
            177,
            msg,
            if self.detach || d.shock > 0. {
                RED
            } else {
                WHITE
            },
        );
        let cargo = r.aboard().map_or_else(
            || "ПУСТО".to_string(),
            |a| format!("{} {}%", a.name(), a.quality),
        );
        p.text(120, 194, &cargo, TEAL);
        p.text(
            245,
            194,
            if d.tape {
                "ГОЛОС +"
            } else if d.fuse {
                "СЕТЬ +"
            } else {
                "СЕТЬ -"
            },
            AMBER,
        );
        p.text(
            313,
            194,
            if d.sealed { "ГАЗ -" } else { "ГАЗ !" },
            if d.sealed { TEAL } else { RED },
        );
        if d.scanned {
            p.dim(rect(103, 39, 263, 18), VOID, 211);
            for (i, a) in d.samples.iter().enumerate() {
                if d.picked.is_none() && socket == Some(Station::Pod(i)) {
                    p.dim(rect(104 + 130 * i, 39, 129, 18), [114, 56, 16, 255], 224);
                    p.fill(rect(104 + 130 * i, 55, 129, 2), AMBER);
                }
                p.text(
                    108 + 130 * i,
                    44,
                    &format!(
                        "{} {} {}%",
                        if i == 0 { "А" } else { "Б" },
                        a.name(),
                        a.quality
                    ),
                    if d.picked == Some(i) { TEAL } else { WHITE },
                );
            }
        }
        // North-up service chart. Each dot is at the matching world position.
        p.dim(rect(17, 41, 72, 72), VOID, 214);
        let map = |x: f32, y: f32| [53. + x * 7., 107. - y * 4.];
        for (x, y, ink) in [
            (0., 1., TEAL),
            (-2.5, TECH, if d.fuse { MUTED } else { AMBER }),
            (2.5, TECH, if d.sealed { MUTED } else { RED }),
            (-2.5, RACK, ICE),
            (2.5, RACK, ICE),
            (0., PHONE, if d.tape { MUTED } else { AMBER }),
        ] {
            p.ring(map(x, y), 2.6, 2.6, ink, 252);
        }
        for side in [-1., 1.] {
            segment(p, map(3.45 * side, 0.), map(3.45 * side, 16.), MUTED, 1);
            segment(
                p,
                map(3.45 * side, DOOR),
                map(if d.open { 1.43 * side } else { 0. }, DOOR),
                if d.open { TEAL } else { RED },
                2,
            );
        }
        let pos = map(d.x, d.y);
        p.ring(pos, 3., 2., WHITE, 255);
        segment(
            p,
            pos,
            [pos[0] + 7. * d.yaw.sin(), pos[1] - 7. * d.yaw.cos()],
            WHITE,
            1,
        );
        p.ring(STICK, 42., 42., VOID, 135);
        p.ring(STICK, 42., 1.5, TEAL, 190);
        let [x, y] = self.stick.map_or([0.; 2], |(_, a)| a);
        p.ring([60. + 28. * x, 158. - 28. * y], 10., 10., TEAL, 200);
        if d.shock > 0. {
            p.fill(rect(0, 0, 480, 3), RED);
            p.fill(rect(0, 213, 480, 3), RED);
        }
    }
}
