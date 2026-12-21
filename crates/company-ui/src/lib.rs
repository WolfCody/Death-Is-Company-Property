// SPDX-License-Identifier: GPL-3.0-or-later
//! Platform-independent presentation for the corporate terminal and suit HUD.
mod bridge;
pub use bridge::Deck;
use company_game::{
    drill::shift::{Payroll, Supply, Title},
    story::{Decision, Flight},
};
mod assessment;
mod lettering;
mod radio;
mod uplink;
pub use radio::RadioPage;

pub mod dzek_preview;
pub mod eva;
pub mod hud;
pub mod ship;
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
    Dock,
    Exchange,
    Helm,
    Orbit,
    Recall,
    Bridge(Deck),
    Walk,
    Briefing,
    Radio(RadioPage),
    Settings,
    Suit,
    Drill,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct LookSensitivity(u8);

impl Default for LookSensitivity {
    fn default() -> Self {
        Self(100)
    }
}
impl LookSensitivity {
    pub fn from_percent(percent: u8) -> Self {
        Self(percent.clamp(50, 150))
    }
    pub const fn percent(self) -> u8 {
        self.0
    }
    pub const fn multiplier(self) -> f32 {
        self.0 as f32 / 100.
    }
    fn next(self) -> Self {
        Self(if self.0 >= 150 {
            50
        } else {
            (self.0 + 5).min(150)
        })
    }
    fn previous(self) -> Self {
        Self(if self.0 <= 50 {
            150
        } else {
            self.0.saturating_sub(5).max(50)
        })
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum FrameRate {
    Fps30,
    Fps60,
    #[default]
    Fps120,
}

impl FrameRate {
    pub const fn as_hz(self) -> u32 {
        match self {
            Self::Fps30 => 30,
            Self::Fps60 => 60,
            Self::Fps120 => 120,
        }
    }
    const fn next(self) -> Self {
        match self {
            Self::Fps30 => Self::Fps60,
            Self::Fps60 => Self::Fps120,
            Self::Fps120 => Self::Fps30,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Settings {
    pub sfx: bool,
    pub music: bool,
    pub four: bool,
    pub look: LookSensitivity,
    pub bodycam: bool,
    pub fps: FrameRate,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            sfx: true,
            music: true,
            four: true,
            look: LookSensitivity::default(),
            bodycam: true,
            fps: FrameRate::default(),
        }
    }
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
const SHIFT: Rect = rect(174, 123, 170, 46);
const DRILL: Rect = rect(135, 181, 209, 44);
const GITHUB: Rect = rect(16, 178, 139, 30);
const YOUTUBE: Rect = rect(161, 178, 133, 30);
const LAB: Rect = rect(128, 181, 104, 44);
const STORY: Rect = rect(240, 181, 104, 44);
const DIRECT_DRILL: Rect = rect(16, 132, 139, 39);
const SETTINGS: Rect = rect(161, 132, 133, 39);
const OPTION_SFX: Rect = rect(16, 52, 160, 27);
const MUSIC: Rect = rect(182, 52, 162, 27);
const OPTION_LOOK: Rect = rect(16, 82, 328, 27);
const OPTION_BODYCAM: Rect = rect(16, 112, 328, 27);
const OPTION_FPS: Rect = rect(16, 142, 160, 27);
const GRIP: Rect = rect(182, 142, 162, 27);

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
    Authorize(company_game::drill::shift::freight::Quote),
    Shift,
    Page(Deck),
    Walk,
    Plan(Flight),
    Arm(Option<Supply>),
    SignTitle(Title),
    Decide(Decision),
    Deploy(Flight),
    Github,
    Youtube,
    Story,
    Call,
    Language,
    First,
    Second,
    Back,
    Next,
    Drill,
    Settings,
    Sfx,
    Music,
    Grip,
    Look,
    LookDown,
    Bodycam,
    Fps,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExternalLink {
    Github,
    Youtube,
}
impl ExternalLink {
    pub fn url(self) -> &'static str {
        match self {
            Self::Github => "https://github.com/WolfCody/Death-Is-Company-Property",
            Self::Youtube => "https://youtube.com/@dzekiwolf?si=32oRe1OFjvPi2Qwr",
        }
    }
}
#[derive(Default)]
pub struct Terminal {
    screen: Screen,
    drill_return: Screen,
    pub campaign: bool,
    pub payroll: Payroll,
    pub flight: Flight,
    // One-flight rental overrides the saved locker until departure.
    gun: Option<Supply>,
    arm_return: Deck,
    from_ship: bool,
    counter: Option<Deck>,
    at_hatch: bool,
    planned: Option<Flight>,
    radio_return: Option<Deck>,
    notice: Option<&'static str>,
    link: Option<ExternalLink>,
    pub paused: bool,
    pub save_error: bool,
    pub receipt: Option<company_game::drill::shift::Receipt>,
    radio_english: bool,
    settings: Settings,
    pressed: Option<(i32, Button)>,
}

impl Terminal {
    pub fn take_link(&mut self) -> Option<ExternalLink> {
        self.link.take()
    }
    pub fn screen(&self) -> Screen {
        self.screen
    }

    pub fn settings(&self) -> Settings {
        self.settings
    }

    pub fn set_settings(&mut self, settings: Settings) {
        self.settings = settings;
    }

    fn hit(&self, p: Option<(usize, usize)>) -> Option<Button> {
        let (x, y) = p?;
        let in_rect = |r: Rect| x >= r.x && x < r.x + r.w && y >= r.y && y < r.y + r.h;
        match self.screen {
            Screen::Bridge(page) => self
                .bridge_keys(page)
                .into_iter()
                .find(|k| in_rect(k.area))
                .map(|k| k.button),
            Screen::Terminal if in_rect(DIRECT_DRILL) => Some(Button::Shift),
            Screen::Terminal if in_rect(SETTINGS) => Some(Button::Settings),
            Screen::Settings if in_rect(MUSIC) => Some(Button::Music),
            Screen::Settings if in_rect(GRIP) => Some(Button::Grip),
            Screen::Settings if in_rect(OPTION_SFX) => Some(Button::Sfx),
            Screen::Settings if in_rect(OPTION_LOOK) && (215..252).contains(&x) => {
                Some(Button::LookDown)
            }
            Screen::Settings if in_rect(OPTION_LOOK) => Some(Button::Look),
            Screen::Settings if in_rect(OPTION_BODYCAM) => Some(Button::Bodycam),
            Screen::Settings if in_rect(OPTION_FPS) => Some(Button::Fps),
            Screen::Terminal if in_rect(GITHUB) => Some(Button::Github),
            Screen::Terminal if in_rect(YOUTUBE) => Some(Button::Youtube),
            Screen::Settings if in_rect(LAB) => Some(Button::Drill),
            Screen::Settings if in_rect(STORY) => Some(Button::Story),
            Screen::Radio(_) => radio::hit(x, y),
            Screen::Briefing if in_rect(radio::CALL) => Some(Button::Call),
            Screen::Briefing if in_rect(NEXT) => Some(Button::Next),
            Screen::Briefing | Screen::Suit | Screen::Settings if in_rect(BACK) => {
                Some(Button::Back)
            }
            Screen::Suit if in_rect(SHIFT) => Some(Button::Shift),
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
                Button::Github => self.link = Some(ExternalLink::Github),
                Button::Youtube => self.link = Some(ExternalLink::Youtube),
                Button::Story => self.screen = Screen::Briefing,
                Button::Call => {
                    self.radio_return = if let Screen::Bridge(page) = self.screen {
                        Some(page)
                    } else {
                        None
                    };
                    self.screen = Screen::Radio(RadioPage::Incoming);
                }
                Button::Language => self.radio_english = !self.radio_english,
                Button::First | Button::Second => {
                    if let Screen::Radio(page) = self.screen {
                        self.screen = page
                            .choose(button == Button::First)
                            .map_or_else(|| self.after_radio(), Screen::Radio);
                    }
                }
                Button::Back => {
                    self.back();
                }
                Button::Walk
                | Button::Plan(_)
                | Button::Authorize(_)
                | Button::Page(_)
                | Button::Arm(_)
                | Button::SignTitle(_)
                | Button::Decide(_)
                | Button::Deploy(_) => self.bridge_action(button),
                Button::Shift if !self.paused => self.arrive(),
                Button::Drill | Button::Shift => {
                    self.campaign = button == Button::Shift;
                    self.drill_return = self.screen;
                    self.screen = Screen::Drill;
                }
                Button::Settings => self.screen = Screen::Settings,
                Button::Music => self.settings.music = !self.settings.music,
                Button::Grip => self.settings.four = !self.settings.four,
                Button::Sfx => self.settings.sfx = !self.settings.sfx,
                Button::Look => self.settings.look = self.settings.look.next(),
                Button::LookDown => self.settings.look = self.settings.look.previous(),
                Button::Bodycam => self.settings.bodycam = !self.settings.bodycam,
                Button::Fps => self.settings.fps = self.settings.fps.next(),
                Button::Next => {
                    self.screen = match self.screen {
                        Screen::Terminal => Screen::Briefing,
                        Screen::Briefing => Screen::Suit,
                        Screen::Suit
                        | Screen::Exchange
                        | Screen::Helm
                        | Screen::Orbit
                        | Screen::Recall
                        | Screen::Dock
                        | Screen::Walk
                        | Screen::Drill
                        | Screen::Settings
                        | Screen::Bridge(_)
                        | Screen::Radio(_) => self.screen,
                    };
                }
            }
        }
        true
    }

    pub fn cancel(&mut self) -> bool {
        self.pressed.take().is_some()
    }

    fn after_radio(&self) -> Screen {
        match self.radio_return {
            Some(Deck::Home) if self.from_ship => Screen::Walk,
            Some(Deck::Home) if self.counter == Some(Deck::Home) => Screen::Dock,
            Some(page) => Screen::Bridge(page),
            None => Screen::Briefing,
        }
    }
    pub fn back(&mut self) -> bool {
        let changed = self.screen != Screen::Terminal || self.pressed.is_some();
        self.cancel();
        self.screen = match self.screen {
            Screen::Terminal | Screen::Briefing | Screen::Settings => Screen::Terminal,
            Screen::Bridge(page) => self.bridge_back(page),
            Screen::Dock => Screen::Terminal,
            Screen::Exchange => Screen::Dock,
            Screen::Helm => Screen::Walk,
            Screen::Orbit => Screen::Recall,
            Screen::Recall => Screen::Orbit,
            Screen::Walk => {
                self.arrive();
                self.screen
            }
            Screen::Suit => Screen::Briefing,
            Screen::Radio(_) => self.after_radio(),
            Screen::Drill => self.drill_return,
        };
        changed
    }

    /// Rasterize the same presentation for Android and for host previews.
    pub fn render(&self, data: SuitReadout, pixels: &mut [Color]) -> bool {
        if self.screen == Screen::Terminal {
            return self.uplink(pixels);
        }
        let Some(pixels) = pixels.get_mut(..WIDTH * HEIGHT) else {
            return false;
        };
        pixels.fill(BLACK);
        let mut c = Canvas(pixels);
        if let Screen::Bridge(page) = self.screen {
            self.render_bridge(&mut c, page);
            return true;
        }
        for y in (32..176).step_by(12) {
            c.fill(rect(0, y, WIDTH, 1), GRID);
        }
        c.fill(rect(0, 0, WIDTH, 30), PANEL);
        c.fill(rect(0, 29, WIDTH, 1), EDGE);
        c.fill(rect(16, 10, 4, 9), AMBER);
        c.text(27, 11, "DIC/P  //  WOLF ENGINE", 1, WHITE);
        c.text(294, 11, "REV 001", 1, MUTED);
        match self.screen {
            Screen::Exchange
            | Screen::Helm
            | Screen::Orbit
            | Screen::Recall
            | Screen::Dock
            | Screen::Walk
            | Screen::Drill
            | Screen::Bridge(_) => return false,
            Screen::Radio(page) => page.render(
                &mut c,
                self.radio_english,
                data.soup_cost,
                self.pressed.map(|(_, button)| button),
            ),
            Screen::Terminal => unreachable!(),
            Screen::Settings => {
                c.text(16, 38, "CREW PREFERENCES  //  TAP TO CHANGE", 1, TEAL);
                let fps = format!("{} FPS", self.settings.fps.as_hz());
                let look = format!("-  {:03}%  +", self.settings.look.percent());
                for (r, key, label, button) in [
                    (OPTION_SFX, "SFX", on_off(self.settings.sfx), Button::Sfx),
                    (OPTION_LOOK, "LOOK SENSITIVITY", look.as_str(), Button::Look),
                    (
                        OPTION_BODYCAM,
                        "BODYCAM EFFECTS",
                        on_off(self.settings.bodycam),
                        Button::Bodycam,
                    ),
                    (MUSIC, "MUSIC", on_off(self.settings.music), Button::Music),
                    (
                        GRIP,
                        "FINGERS",
                        if self.settings.four { "4" } else { "2" },
                        Button::Grip,
                    ),
                    (OPTION_FPS, "LIMIT", fps.as_str(), Button::Fps),
                ] {
                    c.option(r, key, label, self.is_pressed(button));
                }
                c.button(BACK, "< BACK", false, self.is_pressed(Button::Back));
                c.button(LAB, "LAB", false, self.is_pressed(Button::Drill));
                c.button(STORY, "STORY", false, self.is_pressed(Button::Story));
            }
            Screen::Briefing => {
                c.text(16, 40, "CONTRACT 001    /    PT-6 HALF PAY", 1, TEAL);
                c.text(16, 56, "NOON STATION", 2, WHITE);
                c.text(16, 82, "01   SALVAGE THE CANTEEN LOCK", 1, WHITE);
                c.text(16, 97, "02   RETURN TO THE TUG", 1, WHITE);
                c.text(16, 112, "03   LOST GEAR BECOMES DEBT", 1, AMBER);
                c.button(
                    radio::CALL,
                    "РАДИО  /  INCOMING CALL   03:17   >",
                    true,
                    self.is_pressed(Button::Call),
                );
                c.button(BACK, "< BACK", false, self.is_pressed(Button::Back));
                c.button(NEXT, "SUIT CHECK   >", true, self.is_pressed(Button::Next));
            }
            Screen::Suit => {
                c.text(16, 37, "NOON  /  CONTRACT 001", 1, TEAL);
                if self.save_error {
                    c.text(16, 54, "PAYROLL SAVE UNAVAILABLE", 1, RED);
                } else if let Some(r) = &self.receipt {
                    let title = if r.lost {
                        "LOST GEAR +450  /  BODY 0".to_string()
                    } else {
                        format!("SOLD {}   DEBT PAID {}", r.gross, r.paid)
                    };
                    c.text(16, 54, &title, 1, if r.lost { RED } else { TEAL });
                } else {
                    c.text(16, 54, "AMBER = CARGO    TEAL = DOCK", 1, AMBER);
                }
                c.text(
                    16,
                    71,
                    &format!(
                        "HP {}%   BAG {}   SOUP {}",
                        data.health.min(100),
                        data.salvage,
                        data.soup_cost
                    ),
                    1,
                    WHITE,
                );
                c.text(
                    16,
                    88,
                    &format!("CASH {}    DEBT {}", self.payroll.cash, self.payroll.debt),
                    1,
                    AMBER,
                );
                let hp = data.health.min(100);
                c.fill(rect(16, 105, 328, 6), EDGE);
                c.fill(
                    rect(16, 105, 328 * usize::from(hp) / 100, 6),
                    if hp <= 30 { RED } else { TEAL },
                );
                c.text(16, 134, "PM / 8 + 24", 1, WHITE);
                c.text(16, 151, "DOCK AT START", 1, TEAL);
                c.button(
                    SHIFT,
                    if self.paused {
                        "RESUME 001"
                    } else {
                        "В ДОК  >"
                    },
                    true,
                    self.is_pressed(Button::Shift),
                );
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

const fn on_off(enabled: bool) -> &'static str {
    if enabled {
        "ON"
    } else {
        "OFF"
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
            let Some(glyph) = lettering::glyph(ch) else {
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

    fn key_light(&mut self, r: Rect, ink: Color) {
        let glass = if ink == AMBER {
            [91, 56, 33, 255]
        } else {
            [28, 37, 43, 255]
        };
        self.fill(rect(r.x + 1, r.y + 1, r.w - 2, r.h / 2 - 1), glass);
        self.fill(
            rect(r.x + 2, r.y + 2, r.w - 4, 1),
            if ink == AMBER {
                [135, 87, 40, 255]
            } else {
                [54, 71, 79, 255]
            },
        );
        self.fill(rect(r.x + 1, r.y + r.h - 3, r.w - 2, 2), [9, 12, 14, 255]);
        self.fill(rect(r.x + 2, r.y + r.h / 2 - 4, 2, 8), ink);
        for i in 0..3 {
            self.fill(rect(r.x + r.w - 6 - i * 3, r.y + r.h - 5, 2, 1), ink);
        }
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
        if !pressed {
            self.key_light(r, ink);
        }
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

    fn option(&mut self, r: Rect, title: &str, value: &str, pressed: bool) {
        self.fill(r, if pressed { DARK_AMBER } else { PANEL });
        self.outline(r, if pressed { AMBER } else { EDGE });
        if !pressed {
            self.key_light(r, TEAL);
        }
        self.text(r.x + 12, r.y + 10, title, 1, WHITE);
        self.text(r.x + r.w - value.len() * 8 - 28, r.y + 10, value, 1, TEAL);
        self.text(r.x + r.w - 17, r.y + 10, ">", 1, AMBER);
    }
}

#[cfg(test)]
mod menu_tests {
    use super::*;

    fn tap(t: &mut Terminal, x: usize, y: usize) {
        assert!(t.touch_down(1, Some((x, y))));
        assert!(t.touch_up(1, Some((x, y))));
    }

    #[test]
    fn shortcut_returns_to_home_but_contract_drill_returns_to_suit() {
        let mut t = Terminal::default();
        tap(&mut t, 70, 151);
        assert_eq!(t.screen(), Screen::Dock);
        t.open_bridge();
        assert_eq!(t.screen(), Screen::Bridge(crate::Deck::Home));
        tap(&mut t, 55, 155);
        tap(&mut t, 282, 212);
        tap(&mut t, 282, 212);
        assert_eq!(t.screen(), Screen::Drill);
        assert!(t.campaign);
        assert!(t.back());
        assert_eq!(t.screen(), Screen::Terminal);
        tap(&mut t, 285, 150);
        tap(&mut t, 285, 204);
        tap(&mut t, 216, 204);
        assert_eq!(t.screen(), Screen::Suit);
        tap(&mut t, 216, 204);
        assert!(t.back());
        assert_eq!(t.screen(), Screen::Suit);
    }

    #[test]
    fn settings_are_typed_and_commit_only_on_matching_release() {
        let mut t = Terminal::default();
        assert_eq!(t.settings().fps.as_hz(), 120);
        tap(&mut t, 286, 151);
        assert_eq!(t.screen(), Screen::Settings);
        let p = Some((50, 62));
        assert!(t.touch_down(1, p));
        assert!(!t.touch_up(2, p));
        assert!(t.touch_up(1, Some((50, 92))));
        assert!(t.settings().sfx);
        tap(&mut t, 50, 62);
        tap(&mut t, 50, 92);
        tap(&mut t, 50, 122);
        tap(&mut t, 50, 152);
        tap(&mut t, 210, 62);
        tap(&mut t, 210, 152);
        let custom = Settings {
            sfx: false,
            music: false,
            four: false,
            look: LookSensitivity::from_percent(105),
            bodycam: false,
            fps: FrameRate::Fps30,
        };
        assert_eq!(t.settings(), custom);
        tap(&mut t, 50, 205);
        assert_eq!(t.screen(), Screen::Terminal);
        assert_eq!(t.settings(), custom);
        t.set_settings(Settings::default());
        assert_eq!(t.settings(), Settings::default());
    }
}
