// SPDX-License-Identifier: Apache-2.0
//! ABT1 is an ephemeral contact map for the Android reader. All integers
//! are little-endian. Strings count UTF-8 bytes, lists count town IDs.
//! A full 12-town network has 66 pairs. Even with 255-byte names and
//! descriptions the packet fits inside 32 KiB. No save fields are involved.

use aetherbox::{
    trade_winds::{Exchange, Interruption},
    World,
};

const LIMIT: usize = 32 * 1024;

fn string(out: &mut Vec<u8>, value: &str) -> Option<()> {
    out.push(u8::try_from(value.len()).ok()?);
    out.extend_from_slice(value.as_bytes());
    Some(())
}

fn towns(out: &mut Vec<u8>, ids: &[u32]) -> Option<()> {
    out.push(u8::try_from(ids.len()).ok()?);
    for &id in ids {
        out.push(u8::try_from(id).ok()?);
    }
    Some(())
}

fn goods(exchange: Exchange) -> String {
    match exchange {
        Exchange::LocalBarter { timber, stone } => {
            format!("{timber} timber for {stone} stone · Local barter")
        }
        Exchange::CaravanTimber { caravan, units } => {
            format!("{units} timber · Caravan #{caravan}")
        }
        Exchange::CaravanStone { caravan, units } => {
            format!("{units} stone returned · Caravan #{caravan}")
        }
        Exchange::AlliedFood { rations } => format!("{rations} food · Allied aid"),
        Exchange::SupplyShip { passenger, rations } => {
            format!("{rations} food by ship · Worker #{passenger}")
        }
    }
}

pub(super) fn snapshot(world: &World) -> Option<Vec<u8>> {
    let map = world.trade_winds(0);
    let mut ids: Vec<_> = map.groups.iter().flatten().copied().collect();
    ids.sort_unstable();
    let count: usize = map.links.iter().map(|l| l.deliveries.len()).sum();
    let mut out = Vec::with_capacity(19 + 24 * ids.len() + 72 * map.links.len());
    // 19-byte header. Active delivery count is exactly the sum over links.
    // Former deliveries have at least one now-empty endpoint.
    out.extend_from_slice(b"ABT1");
    out.extend_from_slice(&u32::try_from(map.since).ok()?.to_le_bytes());
    out.extend_from_slice(&u32::try_from(map.through).ok()?.to_le_bytes());
    out.push(u8::try_from(ids.len()).ok()?);
    out.push(u8::try_from(map.links.len()).ok()?);
    out.push(u8::try_from(map.hubs.len()).ok()?);
    out.extend_from_slice(&u16::try_from(count).ok()?.to_le_bytes());
    out.extend_from_slice(&u16::try_from(map.former.len()).ok()?.to_le_bytes());
    for id in ids {
        out.push(u8::try_from(id).ok()?);
        string(&mut out, &world.town_name(id)?)?;
    }
    for hub in map.hubs {
        out.push(u8::try_from(hub.town).ok()?);
    }
    for link in map.links {
        // a < b identifies the link. The last delivery independently names
        // its actual direction, which can be b to a for returning stone.
        out.push(u8::try_from(link.a).ok()?);
        out.push(u8::try_from(link.b).ok()?);
        out.extend_from_slice(&u16::try_from(link.deliveries.len()).ok()?.to_le_bytes());
        let last = link.deliveries.last()?;
        out.push(u8::try_from(last.from).ok()?);
        out.push(u8::try_from(last.to).ok()?);
        out.extend_from_slice(&u32::try_from(last.tick).ok()?.to_le_bytes());
        string(&mut out, &goods(last.goods))?;
        match link.interruption {
            Interruption::Split { left, right } => {
                out.push(1);
                towns(&mut out, &left)?;
                towns(&mut out, &right)?;
            }
            Interruption::Alternative(path) => {
                out.push(2);
                towns(&mut out, &path)?;
            }
        }
    }
    (out.len() <= LIMIT).then_some(out)
}

#[cfg(test)]
mod tests {
    use super::super::{
        ab_android_destroy, ab_android_prepare_export, ab_android_reopen, ab_android_save,
        ab_android_take_export,
    };
    use super::*;
    use aetherbox::{
        journal::{Command, Journal},
        Preset,
    };

    // Exercise the same one-shot host transfer as the Android reader.
    fn read(bytes: &[u8]) -> Vec<u8> {
        unsafe {
            let host = ab_android_reopen(bytes.as_ptr(), bytes.len());
            assert!(!host.is_null());
            let size = ab_android_prepare_export(host, 10);
            assert!((19..=LIMIT).contains(&size));
            let mut data = vec![0; size];
            assert_eq!(ab_android_take_export(host, data.as_mut_ptr(), size), size);
            assert_eq!(ab_android_take_export(host, data.as_mut_ptr(), size), 0);
            let mut after = vec![0; bytes.len()];
            assert_eq!(
                ab_android_save(host, after.as_mut_ptr(), after.len()),
                bytes.len()
            );
            assert_eq!(after, bytes);
            ab_android_destroy(host);
            data
        }
    }

    #[test]
    fn empty_header_and_isolates_survive_host_transfer() {
        let empty = Journal::new(7, Preset::BoxWorld, 64).unwrap().encode();
        let data = read(&empty);
        assert_eq!(&data[..4], b"ABT1");
        assert_eq!(&data[4..], &[0; 15]);
        let (j, w) = aetherbox::three_hearths::prepare().unwrap();
        let data = read(&j.encode());
        assert_eq!(data, snapshot(&w).unwrap());
        assert_eq!(&data[4..19], &[0, 0, 0, 0, 8, 0, 0, 0, 3, 0, 0, 0, 0, 0, 0]);
        assert_eq!(
            &data[19..],
            b"\x01\x0cWillowhollow\x02\x0aCairnwatch\x03\x08Ashreach"
        );
    }

    #[test]
    fn delivery_direction_text_and_bridge_lists_have_exact_boundaries() {
        let (mut j, mut w) = aetherbox::harbor_pact::prepare().unwrap();
        j.commit(
            &mut w,
            Command::Supply {
                origin: 1,
                destination: 2,
            },
        )
        .unwrap();
        while w.civilizations().voyages().iter().any(|v| v.cargo_food > 0) && w.tick() < 120 {
            j.advance(&mut w).unwrap();
        }
        let data = read(&j.encode());
        assert_eq!(data, snapshot(&w).unwrap());
        assert_eq!(&data[12..15], &[2, 1, 0]);
        let mut at = 19;
        for id in 1..=2 {
            assert_eq!(data[at], id);
            at += 2 + usize::from(data[at + 1]);
        }
        assert_eq!(&data[at..at + 2], &[1, 2]);
        assert_eq!(&data[at + 2..at + 4], &data[15..17]);
        assert_eq!(&data[at + 4..at + 6], &[1, 2]);
        assert_eq!(&data[at + 6..at + 10], &(w.tick() as u32).to_le_bytes());
        let end = at + 11 + usize::from(data[at + 10]);
        assert!(std::str::from_utf8(&data[at + 11..end])
            .unwrap()
            .starts_with("12 food by ship · Worker #"));
        assert_eq!(&data[end..], &[1, 1, 1, 1, 2]);

        // Optional cross-language witnesses from the Three Hearths example.
        // The test only reads them. The host never writes snapshots to disk.
        if let Some(dir) = std::env::var_os("AETHERBOX_TRADE_CHECK_DIR") {
            let dir = std::path::PathBuf::from(dir);
            for (stem, links, hubs, deliveries) in [
                ("decision-128", 2, 1, 3),
                ("wait-144", 2, 1, 3),
                ("send-144", 3, 0, 5),
            ] {
                let saved = std::fs::read(dir.join(format!("{stem}.abj"))).unwrap();
                let expected = std::fs::read(dir.join(format!("{stem}.abt"))).unwrap();
                let packet = read(&saved);
                assert_eq!(packet, expected);
                assert_eq!(&packet[12..19], &[3, links, hubs, deliveries, 0, 0, 0]);
                if hubs == 0 {
                    assert!(packet.ends_with(&[2, 3, 2, 1, 3]));
                } else {
                    assert!(packet.ends_with(&[1, 1, 2, 2, 1, 3]));
                }
            }
        }
    }
}
