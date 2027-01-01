//! One buffered touch stroke. No tile is touched before a valid release.
use aetherbox::{
    journal::{Brush, Command, Journal, JournalError, Receipt},
    powers::{BrushShape, Direction, Power},
    paint_stroke::{PaintBatch, PaintStroke},
    presentation::{PaintSelection, WorldUi},
    skyfronts::{FrontKind, FrontSpec},
    view::Camera,
    Tool, World,
};

pub(super) const COMMITTED: i32 = 4;
pub(super) const PARTIAL: i32 = 6;
pub(super) const DISCARDED: i32 = 7;

pub(super) struct Gesture {
    selection: PaintSelection,
    camera: Camera,
    pane: [u16; 2],
    previous: [f32; 2],
    anchor: [u16; 2],
    tip: [u16; 2],
    stroke: PaintStroke,
}

impl Gesture {
    pub(super) fn start(
        selection: PaintSelection,
        camera: Camera,
        pane: [u16; 2],
        point: [f32; 2],
        side: u16,
        tile: [u16; 2],
    ) -> Option<Self> {
        let mut stroke = PaintStroke::new(side).ok()?;
        stroke.sample((tile[0], tile[1])).ok()?;
        Some(Self {
            selection,
            camera,
            pane,
            previous: point,
            anchor: tile,
            tip: tile,
            stroke,
        })
    }

    pub(super) fn matches(
        &self,
        selection: PaintSelection,
        camera: Camera,
        pane: [u16; 2],
    ) -> bool {
        self.selection == selection && self.camera == camera && self.pane == pane
    }

    pub(super) fn preview_spec(&self) -> Option<FrontSpec> {
        let PaintSelection::Skyfront(spec) = self.selection else {
            return None;
        };
        aim_front(spec, self.anchor, self.tip).map(|(spec, _)| spec)
    }

    pub(super) fn previous(&self) -> [f32; 2] {
        self.previous
    }

    pub(super) fn sample(&mut self, point: [f32; 2], tile: [u16; 2]) -> bool {
        if point == self.previous {
            return true;
        }
        self.previous = point;
        if self.stroke.sample((tile[0], tile[1])).is_err() {
            return false;
        }
        self.tip = tile;
        true
    }

    pub(super) fn finish(self, journal: &mut Journal, world: &mut World, ui: &mut WorldUi) -> i32 {
        let Ok(batch) = self.stroke.finish() else {
            return DISCARDED;
        };
        if let PaintSelection::Skyfront(spec) = self.selection {
            return cast_front(spec, self.anchor, self.tip, journal, world, ui);
        }
        let report = apply_batch(self.selection, batch, journal, world);
        if let PaintSelection::Waterline { rain, .. } = self.selection {
            let name = if rain { "Rain line" } else { "Dry line" };
            // A saturated wet tile or already-dry tile may produce an
            // accepted no-op native record. Count writes separately.
            ui.record_outcome(
                report.accepted > 0,
                format!(
                    "{name}: {} of {} tiles changed · {} recorded",
                    report.changed, report.count, report.accepted
                ),
            );
        }
        report.status()
    }
}

fn aim_front(
    mut spec: FrontSpec,
    [x, y]: [u16; 2],
    [end_x, end_y]: [u16; 2],
) -> Option<(FrontSpec, &'static str)> {
    let dx = i32::from(end_x) - i32::from(x);
    let dy = i32::from(end_y) - i32::from(y);
    if dx == 0 && dy == 0 {
        return None;
    }
    // Snap to the dominant cardinal axis, with horizontal winning exact
    // ties. The native strips include the anchor, hence distance + 1.
    let (direction, distance, label) = if dx.abs() >= dy.abs() {
        if dx > 0 { (Direction::East, dx.abs(), "east") }
        else { (Direction::West, dx.abs(), "west") }
    } else if dy > 0 {
        (Direction::South, dy.abs(), "south")
    } else {
        (Direction::North, dy.abs(), "north")
    };
    spec.x = x;
    spec.y = y;
    spec.direction = direction;
    spec.steps = (distance + 1).min(i32::from(spec.steps)) as u8;
    Some((spec, label))
}

fn cast_front(
    spec: FrontSpec,
    anchor: [u16; 2],
    tip: [u16; 2],
    journal: &mut Journal,
    world: &mut World,
    ui: &mut WorldUi,
) -> i32 {
    let Some((spec, label)) = aim_front(spec, anchor, tip) else {
        ui.record_outcome(false, "Drag to another tile to set the front's path");
        return DISCARDED;
    };
    let name = match spec.kind { FrontKind::Rain => "Rain front", FrontKind::Snow => "Snow front" };
    match journal.commit(world, Command::Skyfront(spec)) {
        Ok(Receipt::Skyfront(_)) => {
            ui.record_outcome(true, format!("{name}: {label} · {} strips", spec.steps));
            COMMITTED
        }
        Err(error) => {
            ui.record_outcome(false, format!("{name} rejected: {error}"));
            DISCARDED
        }
        Ok(_) => unreachable!("Skyfront command always yields a skyfront receipt"),
    }
}

struct BatchReport {
    accepted: usize,
    changed: usize,
    count: usize,
}

impl BatchReport {
    fn status(&self) -> i32 {
        if self.accepted == 0 {
            DISCARDED
        } else if self.accepted == self.count {
            COMMITTED
        } else {
            PARTIAL
        }
    }
}

fn apply_batch(
    selection: PaintSelection,
    batch: PaintBatch,
    journal: &mut Journal,
    world: &mut World,
) -> BatchReport {
    let mut report = BatchReport {
        accepted: 0,
        changed: 0,
        count: batch.tiles().len(),
    };
    for &(x, y) in batch.tiles() {
        let command = match selection {
            PaintSelection::Paint(material) => Command::Terrain {
                x,
                y,
                tool: Tool::Paint(material),
            },
            PaintSelection::Biome(profile) => Command::Biome { x, y, profile },
            PaintSelection::Skyfront(_) => continue, // One cast per gesture, never per sample.
            PaintSelection::Waterline { rain, intensity } => Command::Power {
                x,
                y,
                power: if rain { Power::RainHalo } else { Power::Dryspell },
                direction: Direction::North, // Neither action uses direction.
                brush: Some(Brush { shape: BrushShape::Point, radius: 0, intensity }),
            },
        };
        match journal.commit(world, command) {
            Ok(receipt) => {
                report.accepted += 1;
                if matches!(receipt, Receipt::Power(r) if r.changed > 0) {
                    report.changed += 1;
                }
            }
            Err(JournalError::Limit) => break,
            Err(_) => continue,
        }
    }
    report
}

#[cfg(test)]
mod tests {
    use super::*;
    use aetherbox::{biome_brush::Profile, Preset};

    #[test]
    fn release_commits_unique_connected_native_commands_and_replays_exactly() {
        let mut w = World::new(4507, Preset::BoxWorld, 64).unwrap();
        let mut j = Journal::new(4507, Preset::BoxWorld, 64).unwrap();
        let before = j.encode();
        let pane = [640, 640];
        let cam = Camera::fit(64, pane);
        let material = w.cell(24, 26).unwrap().material;
        let tool = PaintSelection::Paint(material);
        let mut drag = Gesture::start(tool, cam, pane, [255., 255.], 64, [25, 25]).unwrap();
        assert!(drag.sample([285., 285.], [28, 28]));
        assert!(drag.sample([255., 255.], [25, 25]));
        let same = drag.matches(tool, cam, pane);
        assert!(same);
        assert!(!drag.matches(PaintSelection::Biome(Profile::WhisperGlade), cam, pane));
        assert!(!drag.matches(tool, cam, [640, 639]));
        assert_eq!(j.encode(), before);
        assert_eq!(drag.finish(&mut j, &mut w, &mut WorldUi::default()), COMMITTED);
        assert_eq!(j.encode().len() - before.len(), 4 * 32);
        for xy in 25..=28 {
            assert_eq!(w.cell(xy, xy).unwrap().material, material);
        }
        let (_, cold) = Journal::reopen(&j.encode()).unwrap();
        assert_eq!(
            w.canonical_bytes().unwrap(),
            cold.canonical_bytes().unwrap()
        );
    }

    #[test]
    fn rejects_protected_biome_cells_and_does_not_apply_them_as_terrain() {
        let mut w = World::new(4507, Preset::BoxWorld, 64).unwrap();
        let mut j = Journal::new(4507, Preset::BoxWorld, 64).unwrap();
        assert!(w.cell(24, 26).is_some_and(|c| c.water_mu == 0));
        j.commit(
            &mut w,
            Command::Terrain {
                x: 25,
                y: 26,
                tool: Tool::Rain,
            },
        )
        .unwrap();
        let wet = w.cell(25, 26).unwrap();
        let before = j.encode().len();
        let mut stroke = PaintStroke::new(64).unwrap();
        stroke.sample((24, 26)).unwrap();
        stroke.sample((25, 26)).unwrap();
        let batch = stroke.finish().unwrap();
        assert_eq!(
            apply_batch(
                PaintSelection::Biome(Profile::WhisperGlade),
                batch,
                &mut j,
                &mut w
            ).status(),
            PARTIAL
        );
        assert_eq!(j.encode().len() - before, 32);
        assert_eq!(w.cell(25, 26).unwrap(), wet);
        let (_, cold) = Journal::reopen(&j.encode()).unwrap();
        assert_eq!(
            w.canonical_bytes().unwrap(),
            cold.canonical_bytes().unwrap()
        );
    }
}
