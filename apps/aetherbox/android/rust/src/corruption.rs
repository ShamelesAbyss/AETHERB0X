// SPDX-License-Identifier: Apache-2.0
//! Read the short-lived Aethermire field on demand. The map can show
//! overland flow even in unclaimed wilderness or before the first town.
use super::World;

pub(super) fn observe(world: &World) -> Option<Vec<u8>> {
    let side = usize::from(world.side());
    let mut bytes = Vec::with_capacity(16 + side * side);
    bytes.extend(*b"COR1");
    bytes.extend(u32::from(world.side()).to_le_bytes());
    bytes.extend(world.tick().to_le_bytes());
    bytes.resize(16 + side * side, 0);
    for ((x, y), q) in world.mire().cells() {
        let tile = usize::from(y) * side + usize::from(x);
        *bytes.get_mut(16 + tile)? = u8::try_from(q).ok()?;
    }
    Some(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Command, Journal, Preset};

    #[test]
    fn dominion_aethermire_surveys_live_charge_without_changing_replay() {
        let mut journal = Journal::new(21, Preset::BoxWorld, 32).unwrap();
        let mut world = World::new(21, Preset::BoxWorld, 32).unwrap();
        let clean = observe(&world).unwrap();
        assert_eq!(&clean[..4], b"COR1");
        assert_eq!(&clean[4..8], &32u32.to_le_bytes());
        assert_eq!(&clean[8..16], &0u64.to_le_bytes());
        assert_eq!(&clean[16..], &[0; 1024]);
        // Search off the diagonal so the test catches transposed axes.
        let (x, y) = (0..32)
            .flat_map(|y| (0..32).map(move |x| (x, y)))
            .find(|&(x, y)| {
                let c = world.cell(x, y).unwrap();
                x != y
                    && c.material.is_solid()
                    && c.water_mu < aetherbox::aethermire::WET_LIMIT
                    && c.lava_mu == 0
                    && !c.burning
            })
            .unwrap();
        let index = 16 + usize::from(y) * 32 + usize::from(x);
        for expected in [72u8, 96] {
            journal
                .commit(&mut world, Command::Aethermire { x, y })
                .unwrap();
            let before = journal.encode();
            let packet = observe(&world).unwrap();
            assert_eq!(packet[index], expected);
            if let Ok(dir) = std::env::var("AETHERBOX_MAP_TEST_OUTPUT") {
                let out = std::path::Path::new(&dir);
                std::fs::write(out.join(format!("mire-{expected}.bin")), &packet).unwrap();
            }
            assert_eq!(packet[16..].iter().filter(|&&q| q != 0).count(), 1);
            assert_eq!(before, journal.encode());
            let (_, restored) = Journal::reopen(&before).unwrap();
            assert_eq!(observe(&restored).unwrap(), packet);
        }
        for step in 1u64..=20 {
            journal.advance(&mut world).unwrap();
            let data = observe(&world).unwrap();
            assert_eq!(&data[8..16], &step.to_le_bytes());
            let total: u32 = data[16..].iter().map(|&q| u32::from(q)).sum();
            assert_eq!(
                total,
                world.mire().cells().map(|(_, q)| u32::from(q)).sum::<u32>()
            );
        }
        assert_eq!(&observe(&world).unwrap()[16..], &[0; 1024]);
    }
}
