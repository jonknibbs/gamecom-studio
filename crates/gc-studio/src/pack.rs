//! A rectangle packer for image banks (guillotine, best area fit).

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub x: usize,
    pub y: usize,
    pub w: usize,
    pub h: usize,
}

/// The free space of one 256x256 sheet.
#[derive(Debug, Clone)]
pub struct Space {
    free: Vec<Rect>,
}

pub const SHEET: usize = 256;

impl Space {
    /// An empty sheet.
    pub fn empty() -> Self {
        Space { free: vec![Rect { x: 0, y: 0, w: SHEET, h: SHEET }] }
    }

    /// A sheet whose top-left `w` x `h` is taken (by a background).
    pub fn around(w: usize, h: usize) -> Self {
        let mut free = vec![];
        if w < SHEET {
            free.push(Rect { x: w, y: 0, w: SHEET - w, h: SHEET });
        }
        if h < SHEET {
            free.push(Rect { x: 0, y: h, w, h: SHEET - h });
        }
        Space { free }
    }

    /// Take a `w` x `h` rectangle; None if it doesn't fit.
    pub fn take(&mut self, w: usize, h: usize) -> Option<(usize, usize)> {
        let (i, _) = self
            .free
            .iter()
            .enumerate()
            .filter(|(_, r)| r.w >= w && r.h >= h)
            .min_by_key(|(_, r)| (r.w * r.h, r.y, r.x))?;
        let r = self.free.swap_remove(i);
        // Split the rest along the shorter leftover side, keeping the larger piece whole.
        let (right, below) = if r.w - w > r.h - h {
            (Rect { x: r.x + w, y: r.y, w: r.w - w, h: r.h }, Rect { x: r.x, y: r.y + h, w, h: r.h - h })
        } else {
            (Rect { x: r.x + w, y: r.y, w: r.w - w, h }, Rect { x: r.x, y: r.y + h, w: r.w, h: r.h - h })
        };
        self.free.extend([right, below].into_iter().filter(|r| r.w > 0 && r.h > 0));
        Some((r.x, r.y))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packs_without_overlap_around_a_background() {
        let mut s = Space::around(200, 160);
        let mut placed: Vec<Rect> = vec![Rect { x: 0, y: 0, w: 200, h: 160 }];
        let sizes = [(16, 16), (10, 24), (40, 8), (56, 90), (8, 8), (100, 30), (3, 3)];
        for _ in 0..12 {
            for &(w, h) in &sizes {
                if let Some((x, y)) = s.take(w, h) {
                    let r = Rect { x, y, w, h };
                    assert!(x + w <= SHEET && y + h <= SHEET);
                    for p in &placed {
                        let apart = r.x + r.w <= p.x || p.x + p.w <= r.x || r.y + r.h <= p.y || p.y + p.h <= r.y;
                        assert!(apart, "{r:?} overlaps {p:?}");
                    }
                    placed.push(r);
                }
            }
        }
        let area: usize = placed.iter().map(|r| r.w * r.h).sum();
        assert!(area > SHEET * SHEET * 9 / 10, "fills most of the sheet: {area}");
        assert_eq!(Space::empty().take(257, 1), None);
    }
}
