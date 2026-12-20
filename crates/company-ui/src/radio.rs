// SPDX-License-Identifier: GPL-3.0-or-later
//! Replayable ship radio. No ownership of the contract, settings or drill.
use super::{
    rect, Button, Canvas, Color, Rect, AMBER, BLACK, DARK_AMBER, EDGE, MUTED, PANEL, TEAL, WHITE,
};

pub(super) const CALL: Rect = rect(16, 132, 328, 41);
const EXIT: Rect = rect(8, 4, 88, 36);
const LANG: Rect = rect(284, 4, 68, 36);
const TOP: Rect = rect(16, 151, 328, 38);
const BOTTOM: Rect = rect(16, 194, 328, 38);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RadioPage {
    Incoming,
    Soup,
    Dock,
    Knock,
    Private,
    Open,
}

pub(super) fn hit(x: usize, y: usize) -> Option<Button> {
    [
        (EXIT, Button::Back),
        (LANG, Button::Language),
        (TOP, Button::First),
        (BOTTOM, Button::Second),
    ]
    .into_iter()
    .find(|(r, _)| (r.x..r.x + r.w).contains(&x) && (r.y..r.y + r.h).contains(&y))
    .map(|(_, b)| b)
}

struct Message {
    source: &'static str,
    lines: [&'static str; 4],
    choices: [&'static str; 2],
}

impl RadioPage {
    pub(super) fn choose(self, first: bool) -> Option<Self> {
        use RadioPage::*;
        match self {
            Incoming => Some(if first { Soup } else { Dock }),
            Soup => Some(if first { Knock } else { Dock }),
            Dock => Some(if first { Knock } else { Soup }),
            Knock => Some(if first { Private } else { Open }),
            Private | Open => (!first).then_some(Incoming),
        }
    }

    fn message(self, english: bool) -> Message {
        use RadioPage::*;
        let dispatch = if english {
            "ALLA / DISPATCH"
        } else {
            "АЛЛА / ДИСПЕТЧЕР"
        };
        let listen = if english {
            "LISTEN TO THE SECOND SIGNAL"
        } else {
            "СЛУШАТЬ ВТОРОЙ СИГНАЛ"
        };
        let soup = if english {
            "WHY DOES THE SOUP COST MORE?"
        } else {
            "ПОЧЕМУ СУП ДОРОЖЕ?"
        };
        let dock = if english {
            "WHICH SIDE DO I DOCK ON?"
        } else {
            "КАКИМ БОРТОМ ШВАРТОВАТЬСЯ?"
        };
        let end = if english {
            ["BACK TO CONTRACT", "REPLAY CALL"]
        } else {
            ["К КОНТРАКТУ", "ПОВТОРИТЬ ВЫЗОВ"]
        };
        match (self, english) {
            (Incoming, false) => Message {
                source: dispatch,
                lines: [
                    "ПОЛСТАВКИ, НА СВЯЗИ АЛЛА.",
                    "НА ПОЛДНЕ УЖЕ 11 ЛЕТ НИ ДУШИ.",
                    "ВОЛК, СНИМИ ЗАМОК СО СТОЛОВОЙ.",
                    "СНАЧАЛА ПРОВЕРЬ СВОЙ ТАРИФ.",
                ],
                choices: [soup, dock],
            },
            (Incoming, true) => Message {
                source: dispatch,
                lines: [
                    "HALF PAY, ALLA HERE.",
                    "NOT A SOUL ON NOON FOR 11 YEARS.",
                    "WOLF, BRING ME THE CANTEEN LOCK.",
                    "CHECK YOUR RATES BEFORE YOU GO.",
                ],
                choices: [soup, dock],
            },
            (Soup, false) => Message {
                source: dispatch,
                lines: [
                    "ДУША УЖЕ НАША, ВОЛК.",
                    "А ЗА СУП МЫ ПЛАТИМ ПОВАРУ.",
                    "ПОГОДИ. КТО ТАМ ЕЩЁ НА ЛИНИИ?",
                    "[ ТРИ ЩЕЛЧКА В ЗАМКЕ ]",
                ],
                choices: [listen, dock],
            },
            (Soup, true) => Message {
                source: dispatch,
                lines: [
                    "WE ALREADY OWN YOUR SOUL, WOLF.",
                    "WE STILL HAVE TO PAY THE COOK.",
                    "HOLD ON. WHO ELSE IS ON THIS LINE?",
                    "[ THREE CLICKS FROM A LOCK ]",
                ],
                choices: [listen, dock],
            },
            (Dock, false) => Message {
                source: dispatch,
                lines: [
                    "ПРАВЫМ. ЛЕВЫЙ МЫ ПРОДАЛИ.",
                    "А ТЫ ДУМАЛ, ПОЧЕМУ ПОЛСТАВКИ?",
                    "Я ТВОЮ ЛЕБЁДКУ УЖЕ ОТКЛЮЧИЛА.",
                    "ТОГДА ЧТО ЭТО СТУЧИТ?",
                ],
                choices: [listen, soup],
            },
            (Dock, true) => Message {
                source: dispatch,
                lines: [
                    "STARBOARD. WE SOLD THE PORT SIDE.",
                    "WHY DO YOU THINK IT'S HALF PAY?",
                    "I CUT POWER TO YOUR WINCH.",
                    "SO WHAT'S THAT KNOCKING?",
                ],
                choices: [listen, soup],
            },
            (Knock, false) => Message {
                source: "ШЛЮЗ 06 / НЕТ ИМЕНИ",
                lines: [
                    "НЕ БОЙСЯ. ЭТО Я ЗАМКОМ СТУЧАЛА.",
                    "ТЫ СНАРУЖИ? Я ОТКРОЮ.",
                    "У ТЕБЯ НА РЕЗАКЕ РУЛЕТКА ЕСТЬ?",
                    "[ АЛЛА ПРОСИТ ОСТАТЬСЯ НА ЛИНИИ ]",
                ],
                choices: ["ОТВЕТИТЬ НАЕДИНЕ", "ОСТАВИТЬ ОБЩИЙ КАНАЛ"],
            },
            (Knock, true) => Message {
                source: "LOCK 06 / NO ID",
                lines: [
                    "IT WAS ME. I KNOCKED WITH THE LOCK.",
                    "ARE YOU OUTSIDE? I'LL OPEN UP.",
                    "GOT A MEASURE ON THAT CUTTER?",
                    "[ ALLA WANTS TO STAY ON THE LINE ]",
                ],
                choices: ["ANSWER IN PRIVATE", "KEEP THE LINE OPEN"],
            },
            (Private, false) => Message {
                source: "ШЛЮЗ 06 / ЛИЧНЫЙ",
                lines: [
                    "У КАССЫ НА СТЕНЕ ЕСТЬ ЗАРУБКА.",
                    "ПОМЕРЬ ОТ ПОЛА, ПОЖАЛУЙСТА.",
                    "Я БЫ САМА, НО ОТСЮДА НЕ ВИДНО.",
                    "[ ЗАМОК ОТПУСКАЕТ ДВЕРЬ ]",
                ],
                choices: end,
            },
            (Private, true) => Message {
                source: "LOCK 06 / PRIVATE",
                lines: [
                    "BY THE TILL, A MARK ON THE WALL.",
                    "MEASURE IT FROM THE FLOOR FOR ME?",
                    "I WOULD, BUT I CAN'T SEE THAT FAR.",
                    "[ THE DOOR UNLATCHES ]",
                ],
                choices: end,
            },
            (Open, false) => Message {
                source: dispatch,
                lines: [
                    "ЗАПИШЕМ КАК ШУМ ЗАМКА.",
                    "ВОЛК, ТАМ НЕКОМУ С ТОБОЙ ГОВОРИТЬ.",
                    "[ НА ЛЕНТЕ ОСТАЛСЯ ШЁПОТ ]",
                    "ТОЛЬКО СИНЮЮ ПЛИТКУ НЕ СНИМАЙ.",
                ],
                choices: end,
            },
            (Open, true) => Message {
                source: dispatch,
                lines: [
                    "I'LL LOG IT AS A FAULTY LOCK.",
                    "WOLF, THERE'S NOBODY THERE.",
                    "[ A WHISPER ON THE TAPE ]",
                    "PLEASE LEAVE THE BLUE TILE ALONE.",
                ],
                choices: end,
            },
        }
    }

    pub(super) fn render(
        self,
        c: &mut Canvas<'_>,
        english: bool,
        price: i64,
        pressed: Option<Button>,
    ) {
        let m = self.message(english);
        let ink = if matches!(self, Self::Private | Self::Knock) {
            AMBER
        } else {
            TEAL
        };
        c.fill(rect(0, 0, 360, 240), BLACK);
        c.fill(rect(0, 0, 360, 44), PANEL);
        let mut key = |r: Rect, text: &str, b: Button, color: Color| {
            let down = pressed == Some(b);
            c.fill(r, if down { color } else { BLACK });
            c.outline(r, color);
            c.text(
                r.x + (r.w - text.chars().count() * 8) / 2,
                r.y + 14,
                text,
                1,
                if down { BLACK } else { color },
            );
        };
        key(
            EXIT,
            if english { "< BACK" } else { "< НАЗАД" },
            Button::Back,
            WHITE,
        );
        key(
            LANG,
            if english { "РУС" } else { "ENG" },
            Button::Language,
            TEAL,
        );
        c.text(
            110,
            12,
            if english {
                "PT-6 / HALF PAY"
            } else {
                "ПТ-6 / ПОЛСТАВКИ"
            },
            1,
            WHITE,
        );
        c.text(
            110,
            26,
            if english {
                "ORBIT   //  03:17"
            } else {
                "ОРБИТА  //  03:17"
            },
            1,
            MUTED,
        );
        c.fill(rect(16, 51, 4, 10), ink);
        c.text(26, 52, m.source, 1, ink);
        // A short mark for each of the six active ports on the rescue band.
        for (i, h) in [4, 10, 6, 14, 8, 4].into_iter().enumerate() {
            c.fill(rect(308 + i * 6, 56 - h / 2, 4, h), ink);
        }
        for (i, line) in m.lines.iter().enumerate() {
            let color = if line.starts_with('[') { MUTED } else { WHITE };
            c.text(16, 72 + i * 14, line, 1, color);
        }
        c.fill(rect(16, 128, 328, 16), PANEL);
        c.text(
            22,
            132,
            if english {
                "DEATH  0 CR"
            } else {
                "ГИБЕЛЬ  0 КР"
            },
            1,
            MUTED,
        );
        let cost = if english {
            format!("SOUP  {price} CR")
        } else {
            format!("СУП  {price} КР")
        };
        c.text(338 - cost.chars().count() * 8, 132, &cost, 1, AMBER);
        for ((r, b), label) in [(TOP, Button::First), (BOTTOM, Button::Second)]
            .into_iter()
            .zip(m.choices)
        {
            let down = pressed == Some(b);
            let accent = if b == Button::First { AMBER } else { TEAL };
            c.fill(
                r,
                if down {
                    accent
                } else if b == Button::First {
                    DARK_AMBER
                } else {
                    PANEL
                },
            );
            c.outline(r, if down { BLACK } else { EDGE });
            c.fill(rect(r.x, r.y, 3, r.h), accent);
            c.text(
                r.x + 12,
                r.y + 15,
                ">",
                1,
                if down { BLACK } else { accent },
            );
            c.text(
                r.x + 28,
                r.y + 15,
                label,
                1,
                if down { BLACK } else { WHITE },
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{lettering::glyph, Screen, SuitReadout, Terminal, HEIGHT, WIDTH};

    #[test]
    fn captions_fit_the_panel_and_have_glyphs_in_both_languages() {
        use RadioPage::*;
        for page in [Incoming, Soup, Dock, Knock, Private, Open] {
            for english in [false, true] {
                let message = page.message(english);
                for line in message.lines {
                    assert!(line.chars().count() <= 41, "{line}");
                }
                for choice in message.choices {
                    assert!(choice.chars().count() <= 36, "{choice}");
                }
                for line in message
                    .lines
                    .into_iter()
                    .chain(message.choices)
                    .chain([message.source, "АБВГДЕЁЖЗИЙКЛМНОПРСТУФХЦЧШЩЪЫЬЭЮЯ"])
                {
                    for ch in line.chars().filter(|c| *c != ' ') {
                        assert!(glyph(ch).is_some_and(|g| g != [0; 8]), "{ch} in {line}");
                    }
                }
            }
        }
    }

    fn tap(t: &mut Terminal, x: usize, y: usize) {
        assert!(t.touch_down(3, Some((x, y))));
        assert!(t.touch_up(3, Some((x, y))));
    }

    #[test]
    fn private_and_open_returns_replay_and_direct_suit_route() {
        let mut t = Terminal::default();
        tap(&mut t, 285, 150);
        tap(&mut t, 285, 200);
        tap(&mut t, 170, 148);
        for (y, page) in [
            (165, RadioPage::Soup),
            (165, RadioPage::Knock),
            (165, RadioPage::Private),
            (204, RadioPage::Incoming),
            (204, RadioPage::Dock),
            (165, RadioPage::Knock),
            (204, RadioPage::Open),
        ] {
            tap(&mut t, 170, y);
            assert_eq!(t.screen(), Screen::Radio(page));
        }
        tap(&mut t, 170, 165);
        assert_eq!(t.screen(), Screen::Briefing);
        tap(&mut t, 170, 200);
        assert_eq!(t.screen(), Screen::Suit);
        assert!(t.back());
        assert!(t.back());
        tap(&mut t, 110, 150);
        assert_eq!(t.screen(), Screen::Dock);
        t.open_bridge();
        assert_eq!(t.screen(), Screen::Bridge(crate::Deck::Home));
        tap(&mut t, 55, 155);
        tap(&mut t, 282, 212);
        tap(&mut t, 282, 212);
        assert_eq!(t.screen(), Screen::Drill);
    }

    #[test]
    fn cancel_back_and_language_preserve_the_page_and_use_the_live_price() {
        let mut t = Terminal::default();
        let data = SuitReadout {
            health: 91,
            salvage: 12,
            debt: 450,
            soup_cost: 120,
        };
        let mut pixels = vec![[0; 4]; WIDTH * HEIGHT];
        tap(&mut t, 285, 150);
        tap(&mut t, 285, 200);
        tap(&mut t, 170, 148);
        assert!(t.touch_down(1, Some((80, 161))));
        assert!(t.cancel());
        assert!(!t.touch_up(1, Some((80, 161))));
        assert!(t.render(data, &mut pixels));
        let ru = pixels.clone();
        tap(&mut t, 318, 20);
        assert_eq!(t.screen(), Screen::Radio(RadioPage::Incoming));
        assert!(t.render(data, &mut pixels));
        assert_ne!(ru, pixels);
        tap(&mut t, 318, 20);
        assert!(t.render(data, &mut pixels));
        assert_eq!(ru, pixels);
        assert!(t.render(
            SuitReadout {
                soup_cost: 110,
                ..data
            },
            &mut pixels
        ));
        assert_ne!(ru, pixels);
        assert!(t.back());
        assert_eq!(t.screen(), Screen::Briefing);
        tap(&mut t, 170, 148);
        tap(&mut t, 170, 165);
        tap(&mut t, 45, 20);
        assert_eq!(t.screen(), Screen::Briefing);
    }
}
