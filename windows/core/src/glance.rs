//! How the small pictures of an app's windows stand above the bar.

pub const GAP: f32 = 8.0;
pub const PAD: f32 = 10.0;
/// The line with the title above each picture.
pub const HEAD: f32 = 30.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cards {
    /// How many are shown. With very many windows the last ones have no place.
    pub count: usize,
    pub columns: usize,
    pub rows: usize,
    /// The size of one, with its title.
    pub wide: f32,
    pub tall: f32,
}

impl Cards {
    /// Finds the biggest cards that all fit into this place.
    pub fn new(count: usize, wide: f32, tall: f32) -> Cards {
        let count = count.max(1);
        let mut last = Cards { count: 1, columns: 1, rows: 1, wide: 148.0, tall: HEAD + 92.0 };
        for size in [216.0_f32, 184.0, 148.0] {
            let high = (HEAD + size * 0.6).round();
            let columns = (((wide - 2.0 * PAD + GAP) / (size + GAP)) as usize).max(1).min(count);
            let most = (((tall - 2.0 * PAD + GAP) / (high + GAP)) as usize).max(1);
            let rows = count.div_ceil(columns);
            last = Cards { count: count.min(columns * most), columns, rows: rows.min(most), wide: size, tall: high };
            // One row is easier to read than two, so smaller cards come first.
            if rows == 1 || size == 148.0 && rows <= most {
                return last;
            }
        }
        last
    }

    pub fn size(&self) -> (f32, f32) {
        let whole = |count: usize, one: f32| 2.0 * PAD + count as f32 * (one + GAP) - GAP;
        (whole(self.columns, self.wide), whole(self.rows, self.tall))
    }

    /// The left upper corner of a card, from the corner of the panel.
    pub fn place(&self, at: usize) -> (f32, f32) {
        let (column, row) = (at % self.columns, at / self.columns);
        (PAD + column as f32 * (self.wide + GAP), PAD + row as f32 * (self.tall + GAP))
    }
}

/// The biggest picture of this shape inside a place. A small window is not blown up much.
pub fn inside((wide, tall): (f32, f32), (most, high): (f32, f32)) -> (f32, f32) {
    let share = (most / wide.max(1.0)).min(high / tall.max(1.0)).min(1.0);
    (wide * share, tall * share)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_stays_on_the_screen() {
        for wide in [600.0_f32, 1024.0, 1280.0, 1920.0, 3840.0] {
            for tall in [300.0_f32, 560.0, 900.0] {
                for count in 1..60 {
                    let cards = Cards::new(count, wide, tall);
                    let (w, h) = cards.size();
                    assert!(w <= wide && h <= tall, "{count} {wide} {tall} {cards:?}");
                    assert!(cards.count <= count && cards.count > (cards.rows - 1) * cards.columns);
                    let (x, y) = cards.place(cards.count - 1);
                    assert!(x + cards.wide + PAD <= w + 0.1 && y + cards.tall + PAD <= h + 0.1);
                }
            }
        }
        assert_eq!(Cards::new(3, 1920.0, 900.0).rows, 1);
        assert_eq!(Cards::new(1, 1920.0, 900.0).columns, 1);
        assert_eq!(Cards::new(12, 1920.0, 900.0).count, 12);
    }

    #[test]
    fn keeps_the_shape() {
        assert_eq!(inside((1920.0, 1080.0), (192.0, 120.0)), (192.0, 108.0));
        assert_eq!(inside((100.0, 50.0), (192.0, 120.0)), (100.0, 50.0));
        assert_eq!(inside((500.0, 1000.0), (200.0, 100.0)), (50.0, 100.0));
    }
}
