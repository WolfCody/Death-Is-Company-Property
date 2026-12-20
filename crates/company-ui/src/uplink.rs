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

fn portrait() -> Option<&'static [u8]> {
    static IMAGE: OnceLock<Option<Vec<u8>>> = OnceLock::new();
    IMAGE
        .get_or_init(|| {
            let mut png = png::Decoder::new(Cursor::new(include_bytes!(
                "../../../assets/ui/dzek-link.png"
            )))
            .read_info()
            .ok()?;
            let mut data = vec![0; 224 * 233 * 3];
            let info = png.next_frame(&mut data).ok()?;
            (info.width == 224
                && info.height == 233
                && info.color_type == png::ColorType::Rgb
                && info.bit_depth == png::BitDepth::Eight)
                .then_some(data)
        })
        .as_deref()
}

fn background(out: &mut [Color]) {
    let image = portrait();
    for (i, pixel) in out.iter_mut().enumerate() {
        let (x, y) = (i % WIDTH, i / WIDTH);
        let scan = if y % 3 == 0 { 0.953 } else { 1. };
        let r = (64. + 78. * y as f32 / 216.) * (1. - 0.24 * (x as f32 / 240. - 1.).abs());
        let mut c = [r, r * 0.119, r * 0.116];
        if let Some(img) = image.filter(|_| x >= 256 && y >= 20) {
            let off = ((y - 20) * 224 + x - 256) * 3;
            let blend = ((x as f32 - 273.) / 58.).clamp(0., 1.);
            for k in 0..3 {
                let a = img[off + k] as f32;
                let lit = a * 1.34 + if k == 0 { 12. } else { 3. };
                c[k] += (lit - c[k]) * blend;
            }
        }
        *pixel = [
            (c[0] * scan) as u8,
            (c[1] * scan) as u8,
            (c[2] * scan) as u8,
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
        p.text(321, 196, "WOLF   /   DZEK", CREAM);
        for (x, y, dx, dy) in [
            (308, 32, 1, 1),
            (466, 32, -1, 1),
            (308, 184, 1, -1),
            (466, 184, -1, -1),
        ] {
            for i in 0..10 {
                p.fill(rect((x + i * dx) as usize, y as usize, 1, 1), HAIR);
                p.fill(rect(x as usize, (y + i * dy) as usize, 1, 1), HAIR);
            }
        }
        true
    }
}
