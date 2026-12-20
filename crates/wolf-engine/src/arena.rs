use crate::Vec2;
pub const WIDTH: usize = 27;
pub const HEIGHT: usize = 26;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cell {
    Void,
    Floor,
    Wall,
    Extraction,
    Salvage,
}
#[derive(Clone, Debug)]
pub struct Arena {
    cells: [Cell; WIDTH * HEIGHT],
}
impl Default for Arena {
    fn default() -> Self {
        let mut a = Self {
            cells: [Cell::Floor; WIDTH * HEIGHT],
        };
        for x in 0..WIDTH {
            a.set(x, 0, Cell::Wall);
            a.set(x, HEIGHT - 1, Cell::Wall);
        }
        for y in 0..HEIGHT {
            a.set(0, y, Cell::Wall);
            a.set(WIDTH - 1, y, Cell::Wall);
        }
        for (x, y, w, h) in [
            (5, 5, 2, 7),
            (19, 4, 3, 6),
            (10, 15, 7, 2),
            (4, 21, 5, 1),
            (20, 19, 3, 4),
        ] {
            for yy in y..y + h {
                for xx in x..x + w {
                    a.set(xx, yy, Cell::Wall);
                }
            }
        }
        a.set(13, 2, Cell::Extraction);
        for (x, y) in [(3, 3), (22, 3), (7, 18), (18, 13), (23, 22)] {
            a.set(x, y, Cell::Salvage);
        }
        a
    }
}
impl Arena {
    pub fn cell(&self, x: i32, y: i32) -> Cell {
        if x < 0 || y < 0 || x >= WIDTH as i32 || y >= HEIGHT as i32 {
            Cell::Wall
        } else {
            self.cells[y as usize * WIDTH + x as usize]
        }
    }
    pub fn set(&mut self, x: usize, y: usize, c: Cell) {
        if x < WIDTH && y < HEIGHT {
            self.cells[y * WIDTH + x] = c;
        }
    }
    pub fn walkable(&self, p: Vec2) -> bool {
        !matches!(
            self.cell(p.x.floor() as i32, p.y.floor() as i32),
            Cell::Wall | Cell::Void
        )
    }
    pub fn line_clear(&self, a: Vec2, b: Vec2) -> bool {
        let d = b - a;
        let n = (d.length() * 8.0).ceil() as usize;
        if n == 0 {
            return true;
        }
        (1..n).all(|i| self.walkable(a + d * (i as f32 / n as f32)))
    }
    pub fn salvage_count(&self) -> usize {
        self.cells.iter().filter(|&&c| c == Cell::Salvage).count()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn arena_layout() {
        let a = Arena::default();
        assert_eq!(a.cell(13, 2), Cell::Extraction);
        assert!(a.salvage_count() >= 3);
    }
    #[test]
    fn walls_block_sight() {
        let a = Arena::default();
        assert!(!a.line_clear(Vec2::new(4.5, 7.5), Vec2::new(8.5, 7.5)));
    }
}
