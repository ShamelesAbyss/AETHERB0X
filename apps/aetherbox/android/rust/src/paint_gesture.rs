//! One buffered touch stroke. No tile is touched before a valid release.
use aetherbox::{
    journal::{Command, Journal, JournalError},
    paint_stroke::{PaintBatch, PaintStroke},
    presentation::PaintSelection,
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

    pub(super) fn previous(&self) -> [f32; 2] {
        self.previous
    }

    pub(super) fn sample(&mut self, point: [f32; 2], tile: [u16; 2]) -> bool {
        if point == self.previous {
            return true;
        }
        self.previous = point;
        self.stroke.sample((tile[0], tile[1])).is_ok()
    }

    pub(super) fn finish(self, journal: &mut Journal, world: &mut World) -> i32 {
        let Ok(batch) = self.stroke.finish() else {
            return DISCARDED;
        };
        apply_batch(self.selection, batch, journal, world)
    }
}

fn apply_batch(
    selection: PaintSelection,
    batch: PaintBatch,
    journal: &mut Journal,
    world: &mut World,
) -> i32 {
    let mut accepted = 0;
    let count = batch.tiles().len();
    for &(x, y) in batch.tiles() {
        let command = match selection {
            PaintSelection::Paint(material) => Command::Terrain {
                x,
                y,
                tool: Tool::Paint(material),
            },
            PaintSelection::Biome(profile) => Command::Biome { x, y, profile },
        };
        match journal.commit(world, command) {
            Ok(_) => accepted += 1,
            Err(JournalError::Limit) => break,
            Err(_) => continue,
        }
    }
    if accepted == 0 {
        DISCARDED
    } else if accepted == count {
        COMMITTED
    } else {
        PARTIAL
    }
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
        assert_eq!(drag.finish(&mut j, &mut w), COMMITTED);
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
            ),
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
