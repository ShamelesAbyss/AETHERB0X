//! Public-command primitives shared by migration test fixtures.
use super::{Command, Journal, Receipt, Tool, World};

pub(crate) const HOME: (u16, u16) = (10, 16);
pub(crate) const SITE: (u16, u16) = (16, 16);

pub(crate) fn edit(j: &mut Journal, w: &mut World, x: u16, y: u16, tool: Tool) {
    assert_eq!(
        j.commit(w, Command::Terrain { x, y, tool }).unwrap(),
        Receipt::Terrain
    );
}
