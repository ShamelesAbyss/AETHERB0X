// SPDX-License-Identifier: Apache-2.0
//! Placed settlements for opt-in frontier histories. One site per tile.
use super::*;
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CivicBuildingKind {
    Hall,
    House,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CivicBuilding {
    pub town: u32,
    pub x: u16,
    pub y: u16,
    pub kind: CivicBuildingKind,
    pub stage: Option<BuildStage>,
    pub ordinal: u32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CivicField {
    pub town: u32,
    pub x: u16,
    pub y: u16,
    pub growth: u8,
    pub last_harvest: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CivicLane {
    pub town: u32,
    pub from: Tile,
    pub to: Tile,
    pub passes: u16,
}

#[derive(Default)]
pub(super) struct Frontier {
    buildings: Vec<CivicBuilding>,
    fields: Vec<CivicField>,
    lanes: Vec<CivicLane>,
    claimed: BTreeSet<Tile>,
}

fn extend<T: Copy>(rows: &mut Vec<Vec<T>>, initial: T) {
    let size = rows.len() + 1;
    for row in &mut *rows {
        row.push(initial);
    }
    rows.push(vec![initial; size]);
}

impl Civilizations {
    pub fn is_frontier(&self) -> bool {
        self.frontier.is_some()
    }

    pub fn buildings(&self) -> &[CivicBuilding] {
        self.frontier.as_ref().map_or(&[], |f| &f.buildings)
    }

    pub fn fields(&self) -> &[CivicField] {
        self.frontier.as_ref().map_or(&[], |f| &f.fields)
    }

    pub fn lanes(&self) -> &[CivicLane] {
        self.frontier.as_ref().map_or(&[], |f| &f.lanes)
    }

    pub fn population(&self, town: u32) -> usize {
        self.workers
            .iter()
            .filter(|w| w.town == town && w.hp != 0)
            .count()
    }

    pub fn house_count(&self, town: u32) -> usize {
        if self.is_frontier() {
            self.buildings()
                .iter()
                .filter(|b| b.town == town && b.stage.is_none())
                .count()
        } else {
            self.index(town).map_or(0, |i| self.towns[i].houses.into())
        }
    }

    pub(super) fn can_found_at(&self, tile: Tile) -> bool {
        self.frontier
            .as_ref()
            .map_or(self.towns.len() < MAX_TOWNS, |f| !f.claimed.contains(&tile))
    }

    pub(super) fn register_hall(&mut self) {
        let Some(f) = self.frontier.as_mut() else {
            return;
        };
        let t = *self.towns.last().expect("new town");
        self.fortified.push(false);
        self.fort_hp.push(0);
        self.construction.push(None);
        self.leaders.push(None);
        extend(&mut self.relations, Relation::Neutral);
        extend(&mut self.accords, Accord::None);
        extend(&mut self.last_decrees, None);
        extend(&mut self.grievances, 0);
        extend(&mut self.dispute_causes, None);
        f.claimed.insert((t.x, t.y));
        f.buildings.push(CivicBuilding {
            town: t.id,
            x: t.x,
            y: t.y,
            kind: CivicBuildingKind::Hall,
            stage: None,
            ordinal: 0,
        });
    }
}
