// SPDX-License-Identifier: GPL-3.0-or-later
use company_ui::{SuitReadout, Terminal, HEIGHT, WIDTH};
use std::io::{self, Write as _};

fn main() -> io::Result<()> {
    let mut terminal = Terminal::default();
    let data = SuitReadout {
        health: 100,
        salvage: 0,
        debt: 0,
        soup_cost: 120,
    };
    let mut output = io::stdout().lock();
    let mut screen = vec![[0; 4]; WIDTH * HEIGHT];
    let mut images = Vec::new();
    for next in [(285, 150), (285, 200), (20, 200)] {
        terminal.render(data, &mut screen);
        images.push(screen.clone());
        terminal.touch_down(1, Some(next));
        terminal.touch_up(1, Some(next));
    }
    let gap = 12;
    let count = images.len();
    writeln!(
        output,
        "P6\n{} {}\n255",
        WIDTH * count + gap * (count - 1),
        HEIGHT
    )?;
    for y in 0..HEIGHT {
        for (i, image) in images.iter().enumerate() {
            if i > 0 {
                output.write_all(&vec![7; gap * 3])?;
            }
            for pixel in &image[y * WIDTH..(y + 1) * WIDTH] {
                output.write_all(&pixel[..3])?;
            }
        }
    }
    Ok(())
}
