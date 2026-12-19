// SPDX-License-Identifier: GPL-3.0-or-later
//! Platform-independent presentation for the corporate terminal and suit HUD.
use font8x8::{UnicodeFonts, BASIC_FONTS};

pub mod dzek_preview;
pub mod hud;
pub mod test_scene;
pub mod viewmodel;

pub const WIDTH: usize = 360;
pub const HEIGHT: usize = 240;
type Color = [u8; 4];
const BLACK: Color = [11, 14, 16, 255];
const PANEL: Color = [21, 26, 29, 255];
const EDGE: Color = [54, 66, 69, 255];
const GRID: Color = [28, 37, 41, 255];
const WHITE: Color = [235, 229, 215, 255];
const MUTED: Color = [149, 169, 173, 255];
const AMBER: Color = [251, 175, 87, 255];
const DARK_AMBER: Color = [57, 40, 30, 255];
const TEAL: Color = [121, 218, 207, 255];
const RED: Color = [255, 116, 112, 255];

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Screen {
    #[default]
    Terminal,
    Briefing,
    Suit,
    Drill,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SuitReadout {
    pub health: u8,
    pub salvage: u32,
    pub debt: i64,
    pub soup_cost: i64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Rect {
    x: usize,
    y: usize,
    w: usize,
    h: usize,
}

const fn rect(x: usize, y: usize, w: usize, h: usize) -> Rect {
    Rect { x, y, w, h }
}

const BACK: Rect = rect(16, 181, 104, 44);
const NEXT: Rect = rect(128, 181, 216, 44);
const DRILL: Rect = rect(135, 181, 209, 44);
const OPEN: Rect = rect(16, 181, 328, 44);

/// Uniform fit into the safe content area. Input uses the same fit as painting.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Viewport {
    pub left: f32,
    pub top: f32,
    pub scale: f32,
    width: usize,
    height: usize,
}

impl Viewport {
    pub fn fit(left: usize, top: usize, width: usize, height: usize) -> Option<Self> {
        Self::fit_canvas([left, top, width, height], WIDTH, HEIGHT)
    }

    pub fn fit_canvas([left, top, width, height]: [usize; 4], w: usize, h: usize) -> Option<Self> {
        if width == 0 || height == 0 || w == 0 || h == 0 {
            return None;
        }
        let scale = (width as f32 / w as f32).min(height as f32 / h as f32);
        Some(Self {
            left: left as f32 + (width as f32 - w as f32 * scale) * 0.5,
            top: top as f32 + (height as f32 - h as f32 * scale) * 0.5,
            scale,
            width: w,
            height: h,
        })
    }

    pub fn local_xy(self, x: f32, y: f32) -> [f32; 2] {
        [(x - self.left) / self.scale, (y - self.top) / self.scale]
    }

    pub fn logical(self, x: f32, y: f32) -> Option<(usize, usize)> {
        let [x, y] = self.local_xy(x, y);
        if (0.0..self.width as f32).contains(&x) && (0.0..self.height as f32).contains(&y) {
            Some((x as usize, y as usize))
        } else {
            None
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Button {
    Back,
    Next,
    Drill,
}

#[derive(Default)]
pub struct Terminal {
    screen: Screen,
    pressed: Option<(i32, Button)>,
}

impl Terminal {
    pub fn screen(&self) -> Screen {
        self.screen
    }

    fn hit(&self, p: Option<(usize, usize)>) -> Option<Button> {
        let (x, y) = p?;
        let in_rect = |r: Rect| x >= r.x && x < r.x + r.w && y >= r.y && y < r.y + r.h;
        match self.screen {
            Screen::Terminal if in_rect(OPEN) => Some(Button::Next),
            Screen::Briefing if in_rect(NEXT) => Some(Button::Next),
            Screen::Briefing | Screen::Suit if in_rect(BACK) => Some(Button::Back),
            Screen::Suit if in_rect(DRILL) => Some(Button::Drill),
            _ => None,
        }
    }

    pub fn touch_down(&mut self, id: i32, p: Option<(usize, usize)>) -> bool {
        if self.pressed.is_some() {
            return false;
        }
        self.pressed = self.hit(p).map(|button| (id, button));
        self.pressed.is_some()
    }

    pub fn touch_up(&mut self, id: i32, p: Option<(usize, usize)>) -> bool {
        let Some((owner, button)) = self.pressed else {
            return false;
        };
        if id != owner {
            return false;
        }
        self.pressed = None;
        if self.hit(p) == Some(button) {
            match button {
                Button::Back => {
                    self.back();
                }
                Button::Drill => self.screen = Screen::Drill,
                Button::Next => {
                    self.screen = match self.screen {
                        Screen::Terminal => Screen::Briefing,
                        Screen::Briefing => Screen::Suit,
                        Screen::Suit | Screen::Drill => self.screen,
                    };
                }
            }
        }
        true
    }

    pub fn cancel(&mut self) -> bool {
        self.pressed.take().is_some()
    }

    pub fn back(&mut self) -> bool {
        let changed = self.screen != Screen::Terminal || self.pressed.is_some();
        self.cancel();
        self.screen = match self.screen {
            Screen::Terminal | Screen::Briefing => Screen::Terminal,
            Screen::Suit => Screen::Briefing,
            Screen::Drill => Screen::Suit,
        };
        changed
    }

    /// Rasterize the same presentation for Android and for host previews.
    pub fn render(&self, data: SuitReadout, pixels: &mut [Color]) -> bool {
        let Some(pixels) = pixels.get_mut(..WIDTH * HEIGHT) else {
            return false;
        };
        pixels.fill(BLACK);
        let mut c = Canvas(pixels);
        for y in (32..176).step_by(12) {
            c.fill(rect(0, y, WIDTH, 1), GRID);
        }
        c.fill(rect(0, 0, WIDTH, 30), PANEL);
        c.fill(rect(0, 29, WIDTH, 1), EDGE);
        c.fill(rect(16, 10, 4, 9), AMBER);
        c.text(27, 11, "DIC/P  //  CREW TERMINAL", 1, WHITE);
        c.text(294, 11, "REV 001", 1, MUTED);
        match self.screen {
            Screen::Drill => return false,
            Screen::Terminal => {
                c.text(16, 43, "SALVAGE DIVISION", 1, TEAL);
                c.text(16, 64, "DEATH IS", 2, WHITE);
                c.text(16, 84, "COMPANY", 2, WHITE);
                c.text(16, 104, "PROPERTY", 2, AMBER);
                c.text(16, 135, "DEATH IS A PAYROLL EVENT.", 1, MUTED);
                c.text(16, 150, "SOUP COSTS MORE THAN YOU.", 1, MUTED);
                c.stamp();
                c.button(
                    OPEN,
                    "OPEN CONTRACT   >",
                    true,
                    self.is_pressed(Button::Next),
                );
            }
            Screen::Briefing => {
                c.text(16, 44, "CONTRACT 001   /   SALVAGE", 1, TEAL);
                c.text(16, 62, "DERELICT STATION", 2, WHITE);
                c.text(16, 96, "01   RECOVER COMPANY CARGO", 1, WHITE);
                c.text(16, 116, "02   REACH EXTRACTION", 1, WHITE);
                c.text(16, 136, "03   LOST GEAR BECOMES DEBT", 1, AMBER);
                c.text(16, 159, "NO FREE SOUP. NO FINAL DEATH.", 1, MUTED);
                c.button(BACK, "< BACK", false, self.is_pressed(Button::Back));
                c.button(NEXT, "SUIT CHECK   >", true, self.is_pressed(Button::Next));
            }
            Screen::Suit => {
                c.text(16, 44, "SUIT CHECK   /   PREFLIGHT", 1, TEAL);
                c.text(16, 64, "VITALS", 2, WHITE);
                let hp = data.health.min(100);
                let vital = if hp <= 30 { RED } else { TEAL };
                c.text(16, 91, &format!("HEALTH {:03}%", hp), 1, vital);
                c.fill(rect(16, 105, 328, 6), EDGE);
                c.fill(rect(16, 105, 328 * usize::from(hp) / 100, 6), vital);
                c.text(16, 124, &format!("SALVAGE {:04}", data.salvage), 1, WHITE);
                c.text(16, 141, &format!("DEBT {} CR", data.debt), 1, AMBER);
                c.text(16, 158, &format!("SOUP {} CR", data.soup_cost), 1, MUTED);
                c.button(BACK, "< BACK", false, self.is_pressed(Button::Back));
                c.button(
                    DRILL,
                    "GUNTEST  /  LAB",
                    true,
                    self.is_pressed(Button::Drill),
                );
            }
        }
        true
    }

    fn is_pressed(&self, button: Button) -> bool {
        self.pressed.is_some_and(|(_, p)| p == button)
    }
}

struct Canvas<'a>(&'a mut [Color]);

impl Canvas<'_> {
    fn fill(&mut self, r: Rect, color: Color) {
        let right = r.x.saturating_add(r.w).min(WIDTH);
        if r.x >= right {
            return;
        }
        for y in r.y..r.y.saturating_add(r.h).min(HEIGHT) {
            self.0[y * WIDTH + r.x..y * WIDTH + right].fill(color);
        }
    }

    fn text(&mut self, x: usize, y: usize, text: &str, scale: usize, color: Color) {
        let advance = 8 * scale;
        for (index, ch) in text.chars().enumerate() {
            let left = x + index * advance;
            if left + advance > WIDTH {
                break;
            }
            let Some(glyph) = BASIC_FONTS.get(ch) else {
                continue;
            };
            for (row, bits) in glyph.into_iter().enumerate() {
                for col in 0..8 {
                    if bits & (1 << col) != 0 {
                        self.fill(
                            rect(left + col * scale, y + row * scale, scale, scale),
                            color,
                        );
                    }
                }
            }
        }
    }

    fn outline(&mut self, r: Rect, color: Color) {
        self.fill(rect(r.x, r.y, r.w, 1), color);
        self.fill(rect(r.x, r.y + r.h - 1, r.w, 1), color);
        self.fill(rect(r.x, r.y, 1, r.h), color);
        self.fill(rect(r.x + r.w - 1, r.y, 1, r.h), color);
    }

    fn button(&mut self, r: Rect, text: &str, primary: bool, pressed: bool) {
        let ink = if primary { AMBER } else { WHITE };
        self.fill(
            r,
            if pressed {
                ink
            } else if primary {
                DARK_AMBER
            } else {
                PANEL
            },
        );
        self.outline(r, if primary { AMBER } else { EDGE });
        if primary {
            self.fill(rect(r.x, r.y, 4, r.h), AMBER);
        }
        self.text(
            r.x + 12,
            r.y + 18,
            text,
            1,
            if pressed { BLACK } else { ink },
        );
    }

    // Small diegetic ownership stamp; no art dependency.
    fn stamp(&mut self) {
        let r = rect(254, 54, 90, 70);
        self.fill(r, PANEL);
        self.outline(r, EDGE);
        self.fill(rect(255, 55, 88, 2), AMBER);
        self.text(266, 66, "ASSET", 1, MUTED);
        self.text(266, 79, "OWNED", 1, AMBER);
        for (x, w) in [
            (266, 2),
            (270, 4),
            (276, 1),
            (279, 2),
            (284, 5),
            (292, 2),
            (297, 1),
            (301, 3),
            (306, 2),
            (310, 5),
            (317, 2),
            (321, 1),
            (325, 4),
        ] {
            self.fill(rect(x, 99, w, 13), MUTED);
        }
    }
}
