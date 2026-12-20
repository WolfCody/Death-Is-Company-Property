//! Render four bridge pages through the same input and canvas as the Android build.
use company_ui::{SuitReadout, Terminal, HEIGHT, WIDTH};
use std::io::{self, Write};

fn main() -> io::Result<()> {
    let mut ui = Terminal::default();
    let data = SuitReadout {
        health: 100,
        salvage: 0,
        debt: 0,
        soup_cost: 120,
    };
    let mut pages = Vec::new();
    for points in [
        &[(105, 150)][..],
        &[(285, 155), (105, 93)],
        &[(110, 212), (166, 154)],
        &[(40, 212), (56, 154), (282, 212)],
    ] {
        for &p in points {
            assert!(ui.touch_down(1, Some(p)));
            assert!(ui.touch_up(1, Some(p)));
        }
        let mut pixels = vec![[0; 4]; WIDTH * HEIGHT];
        assert!(ui.render(data, &mut pixels));
        pages.push(pixels);
    }
    let mut output = io::BufWriter::new(io::stdout().lock());
    writeln!(output, "P6\n{} {}\n255", 2 * WIDTH + 8, 2 * HEIGHT + 8)?;
    for y in 0..2 * HEIGHT + 8 {
        for x in 0..2 * WIDTH + 8 {
            let (i, j) = (x % (WIDTH + 8), y % (HEIGHT + 8));
            if i < WIDTH && j < HEIGHT {
                let page = x / (WIDTH + 8) + 2 * (y / (HEIGHT + 8));
                output.write_all(&pages[page][j * WIDTH + i][..3])?;
            } else {
                output.write_all(&[49, 61, 67])?;
            }
        }
    }
    output.flush()
}
