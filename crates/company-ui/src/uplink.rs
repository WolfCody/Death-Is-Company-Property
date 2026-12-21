// SPDX-License-Identifier: GPL-3.0-or-later
//! The personal uplink uses the wide HUD raster, including its touch coordinates.
use super::{
    hud::{Paint, HEIGHT, WIDTH},
    *,
};
use std::{io::Cursor, sync::OnceLock};

const CREAM: Color = [255, 238, 215, 255];
const GOLD: Color = [246, 187, 116, 255];
const HAIR: Color = [155, 59, 54, 255];
const ROSE: Color = [241, 117, 101, 255];
const PAPER: Color = [244, 202, 184, 255];

// An alpha-only stencil for the terminal glass. Its colour always comes
// from the same phosphor gradient as the rest of the background.
const BUST: usize = 208;
const TOP: usize = 27;
const LEFT: usize = WIDTH - BUST + 2;

fn silhouette() -> Option<&'static [u8]> {
    static IMAGE: OnceLock<Option<Vec<u8>>> = OnceLock::new();
    IMAGE
        .get_or_init(|| {
            let mut png = png::Decoder::new(Cursor::new(include_bytes!(
                "../../../assets/ui/dzek-link.png"
            )))
            .read_info()
            .ok()?;
            let mut data = vec![0; BUST * BUST];
            let info = png.next_frame(&mut data).ok()?;
            (info.width == BUST as u32
                && info.height == BUST as u32
                && info.color_type == png::ColorType::Grayscale
                && info.bit_depth == png::BitDepth::Eight)
                .then_some(data)
        })
        .as_deref()
}

fn background(out: &mut [Color]) {
    let mask = silhouette();
    for (i, pixel) in out.iter_mut().enumerate() {
        let (x, y) = (i % WIDTH, i / WIDTH);
        let scan = if y % 3 == 0 { 0.953 } else { 1. };
        let r = (64. + 78. * y as f32 / 216.) * (1. - 0.24 * (x as f32 / 240. - 1.).abs());
        let ink = if x >= LEFT && y >= TOP {
            mask.map_or(0., |m| f32::from(m[(y - TOP) * BUST + x - LEFT]) / 255.)
        } else {
            0.
        };
        let grid = if x % 19 == 0 || (y + 2) % 19 == 0 {
            5.
        } else {
            0.
        };
        let d = (x as f32 - 379.) * (x as f32 - 379.) + (y as f32 - 120.) * (y as f32 - 120.);
        let halo = if (6750.0..6950.0).contains(&d) {
            55.
        } else {
            39. * (1. - d / 13500.).max(0.)
        };
        let light = (r + grid + halo) * scan * (1. - 0.78 * ink);
        *pixel = [
            light as u8,
            (light * 0.119) as u8,
            (light * 0.116) as u8,
            255,
        ];
    }
}

fn title(p: &mut Paint<'_>, x: usize, y: usize, text: &str) {
    for (j, ch) in text.chars().enumerate() {
        if let Some(rows) = lettering::glyph(ch) {
            for (k, row) in rows.into_iter().enumerate() {
                for bit in 0..8 {
                    if row & (1 << bit) != 0 {
                        p.fill(rect(x + 16 * j + 2 * bit, y + k * 2, 2, 2), CREAM);
                    }
                }
            }
        }
    }
}
impl Terminal {
    pub(super) fn uplink(&self, out: &mut [Color]) -> bool {
        let Some(out) = out.get_mut(..WIDTH * HEIGHT) else {
            return false;
        };
        background(out);
        let mut p = Paint(out);
        p.fill(rect(0, 0, WIDTH, 20), [42, 39, 41, 255]);
        p.fill(rect(0, 19, WIDTH, 1), [86, 67, 63, 255]);
        let green = [172, 208, 90, 255];
        for i in 0..17 {
            let dy = (i as i32 - 8).unsigned_abs() as usize / 2;
            p.fill(rect(12 + i, 5 + dy, 1, 9 - 2 * dy), green);
        }
        p.ring([20., 9.], 3., 3., PANEL, 255);
        p.fill(rect(20, 8, 2, 2), green);
        p.text(35, 6, "ПЕРСОНАЛЬНЫЙ КАНАЛ", GOLD);
        p.text(209, 6, "УЗЕЛ 06  /  ОЛОВО", MUTED);
        p.text(378, 6, "СЕТЬ", PAPER);
        for i in 0..5 {
            p.fill(rect(418 + i * 5, 13 - i * 2, 3, i * 2 + 2), green);
        }
        p.text(451, 6, "06", GOLD);
        for (x, y, l, r) in [
            (295, 32, 295, 32),
            (456, 32, 467, 32),
            (295, 194, 295, 183),
            (456, 194, 467, 183),
        ] {
            p.fill(rect(x, y, 12, 1), ROSE);
            p.fill(rect(l, r, 1, 12), ROSE);
        }
        for j in 0..19 {
            p.fill(
                rect(450, 64 + j * 5, if j % 3 == 0 { 8 } else { 3 }, 1),
                HAIR,
            );
        }
        p.text(306, 187, "ID / 06", ROSE);
        for j in 0..29 {
            if j * 13 % 7 < 5 {
                p.fill(rect(382 + j * 2, 187, 1 + j % 2, 7), ROSE);
            }
        }
        p.text(16, 32, "С ВОЗВРАЩЕНИЕМ, ДЖЕК.", PAPER);
        title(&mut p, 16, 50, "DEATH IS");
        title(&mut p, 16, 68, "COMPANY PROPERTY");
        p.fill(rect(16, 90, 278, 1), HAIR);
        p.text(16, 99, "СЧЁТ", GOLD);
        p.text(
            61,
            99,
            &format!("{} КР", self.payroll.cash.min(999999)),
            CREAM,
        );
        p.text(156, 99, "ДОЛГ", GOLD);
        p.text(
            199,
            99,
            &format!("{} КР", self.payroll.debt.min(999999)),
            CREAM,
        );
        let status = if self.save_error {
            "СБОЙ СОХРАНЕНИЯ"
        } else if self.paused {
            "РЕЙС ПРИОСТАНОВЛЕН"
        } else if self.payroll.book.pending() {
            "ГРУЗ ЖДЁТ ПОДПИСИ НА ПРИЁМКЕ"
        } else {
            "ПТ-6 ПОЛСТАВКИ  /  У ПРИЧАЛА"
        };
        p.text(16, 115, status, if self.save_error { RED } else { PAPER });
        for (r, button, label) in [
            (
                DIRECT_DRILL,
                Button::Shift,
                if self.paused {
                    "ПРОДОЛЖИТЬ >"
                } else {
                    "В ДОК  >"
                },
            ),
            (SETTINGS, Button::Settings, "НАСТРОЙКИ"),
            (GITHUB, Button::Github, "GITHUB"),
            (YOUTUBE, Button::Youtube, "YOUTUBE"),
        ] {
            let primary = button == Button::Shift;
            let down = self.is_pressed(button);
            let link = r.y > 171;
            if !link {
                p.fill(
                    r,
                    if down {
                        CREAM
                    } else if primary {
                        [232, 184, 117, 255]
                    } else {
                        [68, 14, 20, 255]
                    },
                );
                p.fill(rect(r.x, r.y, r.w, 1), if primary { CREAM } else { ROSE });
                p.fill(
                    rect(r.x, r.y + r.h - 1, r.w, 1),
                    if primary { [191, 114, 62, 255] } else { HAIR },
                );
            } else {
                p.dim(r, BLACK, if down { 200 } else { 94 });
            }
            if !down && !link {
                p.dim(
                    rect(r.x + 1, r.y + r.h / 2, r.w - 2, r.h / 2 - 1),
                    BLACK,
                    31,
                );
                for i in 0..3 {
                    p.fill(
                        rect(r.x + r.w - 8 - i * 4, r.y + r.h - 6, 2, 1),
                        if primary { PANEL } else { GOLD },
                    );
                }
            }
            let ink = if link {
                GOLD
            } else if primary || down {
                [44, 17, 20, 255]
            } else {
                CREAM
            };
            let cy = r.y + r.h / 2;
            p.ring([(r.x + 15) as f32, cy as f32], 5., 1.3, ink, 255);
            p.fill(rect(r.x + 14, cy - 1, 3, 3), ink);
            p.text(r.x + 30, cy - 3, label, ink);
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shadow_is_tinted_by_the_background_and_clear_of_the_controls() {
        let m = silhouette().expect("embedded Dzek stencil");
        assert!(m.iter().any(|&a| a < 5) && m.iter().any(|&a| a > 250));
        let mut pixels = vec![[0; 4]; WIDTH * HEIGHT];
        background(&mut pixels);
        let row = &pixels[100 * WIDTH..101 * WIDTH];
        assert!(row[380][0] < row[295][0] / 2);
        for y in 0..HEIGHT - TOP {
            assert!(m[y * BUST..y * BUST + SETTINGS.x + SETTINGS.w - LEFT]
                .iter()
                .all(|&a| a < 20));
        }
    }
}
