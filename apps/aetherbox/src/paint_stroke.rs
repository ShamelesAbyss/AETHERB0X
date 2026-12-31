//! Bounded tile sampling for a pending paint gesture. A completed batch is
//! only a candidate list: accepting it never runs powers, ticks, or writes.

pub const MAX_STROKE_TILES: usize = 24;
pub const MAX_STROKE_SAMPLES: usize = 32;
type Tile = (u16, u16);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StrokeError {
    InvalidSide,
    Outside,
    TileLimit,
    SampleLimit,
    Cancelled,
    Empty,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PaintBatch {
    tiles: Vec<Tile>,
}

impl PaintBatch {
    pub fn tiles(&self) -> &[Tile] {
        &self.tiles
    }
}

#[derive(Debug)]
pub struct PaintStroke {
    side: u16,
    last: Option<Tile>,
    samples: usize,
    tiles: Vec<Tile>,
    cancelled: Option<StrokeError>,
}

impl PaintStroke {
    pub fn new(side: u16) -> Result<Self, StrokeError> {
        if side == 0 {
            return Err(StrokeError::InvalidSide);
        }
        Ok(Self {
            side,
            last: None,
            samples: 0,
            tiles: Vec::with_capacity(MAX_STROKE_TILES),
            cancelled: None,
        })
    }

    fn invalidate(&mut self, reason: StrokeError) -> StrokeError {
        self.tiles.clear();
        self.last = None;
        *self.cancelled.get_or_insert(reason)
    }

    pub fn cancel(&mut self) {
        self.invalidate(StrokeError::Cancelled);
    }

    pub fn sample(&mut self, tile: Tile) -> Result<(), StrokeError> {
        if let Some(reason) = self.cancelled {
            return Err(reason);
        }
        if tile.0 >= self.side || tile.1 >= self.side {
            return Err(self.invalidate(StrokeError::Outside));
        }
        if self.samples == MAX_STROKE_SAMPLES {
            return Err(self.invalidate(StrokeError::SampleLimit));
        }
        self.samples += 1;
        let (x0, y0) = self.last.unwrap_or(tile);
        let (mut x, mut y) = (i32::from(x0), i32::from(y0));
        let (tx, ty) = (i32::from(tile.0), i32::from(tile.1));
        let (dx, dy) = ((tx - x).abs(), -(ty - y).abs());
        let (sx, sy) = ((tx - x).signum(), (ty - y).signum());
        let mut error = dx + dy;
        loop {
            // Both endpoints are validated u16s and interpolation is
            // monotone in each axis, so these are always in bounds.
            let at = (x as u16, y as u16);
            if !self.tiles.contains(&at) {
                if self.tiles.len() == MAX_STROKE_TILES {
                    return Err(self.invalidate(StrokeError::TileLimit));
                }
                self.tiles.push(at);
            }
            if (x, y) == (tx, ty) {
                break;
            }
            let twice = 2 * error;
            if twice >= dy {
                error += dy;
                x += sx;
            }
            if twice <= dx {
                error += dx;
                y += sy;
            }
        }
        self.last = Some(tile);
        Ok(())
    }

    pub fn finish(self) -> Result<PaintBatch, StrokeError> {
        if let Some(reason) = self.cancelled {
            return Err(reason);
        }
        if self.tiles.is_empty() {
            return Err(StrokeError::Empty);
        }
        Ok(PaintBatch { tiles: self.tiles })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ordered_integer_trace_across_all_samples() {
        let mut stroke = PaintStroke::new(256).unwrap();
        for tile in [(250, 250), (254, 252), (255, 255)] {
            stroke.sample(tile).unwrap();
        }
        assert_eq!(
            stroke.finish().unwrap().tiles(),
            &[
                (250, 250),
                (251, 251),
                (252, 251),
                (253, 252),
                (254, 252),
                (254, 253),
                (255, 254),
                (255, 255)
            ]
        );
    }

    #[test]
    fn reversal_retains_first_occurrence_order() {
        let mut stroke = PaintStroke::new(32).unwrap();
        for tile in [(9, 8), (4, 8), (9, 8), (9, 8), (9, 10)] {
            stroke.sample(tile).unwrap();
        }
        assert_eq!(
            stroke.finish().unwrap().tiles(),
            &[
                (9, 8),
                (8, 8),
                (7, 8),
                (6, 8),
                (5, 8),
                (4, 8),
                (9, 9),
                (9, 10)
            ]
        );
    }

    #[test]
    fn invalid_trailing_sample_and_manual_cancel_are_sticky_and_clear_pending() {
        let mut stroke = PaintStroke::new(16).unwrap();
        stroke.sample((1, 1)).unwrap();
        stroke.sample((5, 5)).unwrap();
        assert_eq!(stroke.sample((16, 5)), Err(StrokeError::Outside));
        assert!(stroke.tiles.is_empty());
        stroke.cancel();
        assert_eq!(stroke.sample((1, 1)), Err(StrokeError::Outside));
        assert_eq!(stroke.finish(), Err(StrokeError::Outside));

        let mut cancelled = PaintStroke::new(16).unwrap();
        cancelled.sample((0, 0)).unwrap();
        cancelled.cancel();
        assert_eq!(cancelled.finish(), Err(StrokeError::Cancelled));
        assert_eq!(
            PaintStroke::new(16).unwrap().finish(),
            Err(StrokeError::Empty)
        );
        assert!(matches!(PaintStroke::new(0), Err(StrokeError::InvalidSide)));
    }

    #[test]
    fn exact_limits_and_long_trace_refuse_without_partial_batch() {
        let mut tiles = PaintStroke::new(u16::MAX).unwrap();
        tiles.sample((0, 0)).unwrap();
        assert_eq!(tiles.sample((u16::MAX - 1, 0)), Err(StrokeError::TileLimit));
        assert!(tiles.tiles.is_empty());
        assert_eq!(tiles.finish(), Err(StrokeError::TileLimit));

        let mut at_limit = PaintStroke::new(32).unwrap();
        at_limit.sample((0, 0)).unwrap();
        at_limit.sample((23, 0)).unwrap();
        assert_eq!(at_limit.finish().unwrap().tiles().len(), MAX_STROKE_TILES);

        let mut samples = PaintStroke::new(32).unwrap();
        for _ in 0..MAX_STROKE_SAMPLES {
            samples.sample((4, 4)).unwrap();
        }
        assert_eq!(samples.sample((4, 4)), Err(StrokeError::SampleLimit));
        assert!(samples.tiles.is_empty());
        assert_eq!(samples.finish(), Err(StrokeError::SampleLimit));
    }
}
