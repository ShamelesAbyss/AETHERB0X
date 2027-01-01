//! Detached naval siege section. Legacy base codec still refuses V020; this
//! stores only V020 siege owners, not treasury, workers, forts or decisions.
use super::*;
use crate::{checkpoint_sections::supports_stage_side, Ruleset};
use std::collections::BTreeSet;

const HEADER: usize = 26;
pub(super) const MAX_BYTES: usize =
    HEADER + MAX_VOYAGES * (23 + 4 * (MAX_SEA_STEPS as usize + 1)) + MAX_MARITIME_EVENTS * 24;

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Fault {
    Bounds,
    Binding,
    Route,
    Receipt,
}

fn binding(c: &Civilizations) -> Result<(), Fault> {
    if c.ruleset != Ruleset::V020 || !supports_stage_side(c.side) || c.tick == u64::MAX {
        return Err(Fault::Binding);
    }
    Ok(())
}

pub(super) fn capture(c: &Civilizations) -> Result<Vec<u8>, Fault> {
    binding(c)?;
    if c.voyages.len() > MAX_VOYAGES || c.maritime_events.len() > MAX_MARITIME_EVENTS {
        return Err(Fault::Bounds);
    }
    let mut bytes = Vec::with_capacity(MAX_BYTES);
    bytes.extend(b"SVX1");
    bytes.extend(c.seed.to_le_bytes());
    bytes.extend(c.side.to_le_bytes());
    bytes.extend(c.tick.to_le_bytes());
    bytes.extend([
        c.voyages.len() as u8,
        c.voyages
            .iter()
            .filter(|v| v.purpose == VoyagePurpose::Siege)
            .count() as u8,
        c.maritime_events.len() as u8,
        c.maritime_events
            .iter()
            .filter(|e| e.purpose == VoyagePurpose::Siege)
            .count() as u8,
    ]);
    for (index, v) in c
        .voyages
        .iter()
        .enumerate()
        .filter(|(_, v)| v.purpose == VoyagePurpose::Siege)
    {
        if !(3..=(MAX_SEA_STEPS as usize + 1)).contains(&v.route.len())
            || v.cursor >= v.route.len()
            || v.cargo_food != 0
        {
            return Err(Fault::Route);
        }
        bytes.push(index as u8);
        for n in [v.origin, v.destination, v.passenger] {
            bytes.extend(n.to_le_bytes());
        }
        bytes.extend([
            v.phase as u8,
            v.cursor as u8,
            v.blocked,
            v.route.len() as u8,
        ]);
        for &(x, y) in &v.route {
            bytes.extend(x.to_le_bytes());
            bytes.extend(y.to_le_bytes());
        }
    }
    for (index, e) in c
        .maritime_events
        .iter()
        .enumerate()
        .filter(|(_, e)| e.purpose == VoyagePurpose::Siege)
    {
        bytes.push(index as u8);
        bytes.extend(e.tick.to_le_bytes());
        for n in [e.origin, e.destination, e.passenger] {
            bytes.extend(n.to_le_bytes());
        }
        bytes.push(e.kind as u8);
        bytes.extend(e.cargo_food.to_le_bytes());
    }
    // Verify exact strip/merge shape against ordinary already-authenticated
    // base owners, without replaying, re-debiting, or modifying live state.
    let (voyages, events) = decode(&bytes, c)?;
    if voyages != c.voyages || events != c.maritime_events {
        return Err(Fault::Binding);
    }
    Ok(bytes)
}

fn take<const N: usize>(bytes: &mut &[u8]) -> Result<[u8; N], Fault> {
    if bytes.len() < N {
        return Err(Fault::Bounds);
    }
    let (head, rest) = bytes.split_at(N);
    *bytes = rest;
    head.try_into().map_err(|_| Fault::Bounds)
}

type Owners = (Vec<Voyage>, VecDeque<MaritimeEvent>);

fn decode(mut bytes: &[u8], base: &Civilizations) -> Result<Owners, Fault> {
    binding(base)?;
    if !(HEADER..=MAX_BYTES).contains(&bytes.len()) || take::<4>(&mut bytes)? != *b"SVX1" {
        return Err(Fault::Bounds);
    }
    if u64::from_le_bytes(take(&mut bytes)?) != base.seed
        || u16::from_le_bytes(take(&mut bytes)?) != base.side
        || u64::from_le_bytes(take(&mut bytes)?) != base.tick
    {
        return Err(Fault::Binding);
    }
    let [all_v, extra_v, all_e, extra_e] = take(&mut bytes)?;
    let (all_v, extra_v, all_e, extra_e) = (
        all_v as usize,
        extra_v as usize,
        all_e as usize,
        extra_e as usize,
    );
    let mut voyages: Vec<_> = base
        .voyages
        .iter()
        .filter(|v| v.purpose != VoyagePurpose::Siege)
        .cloned()
        .collect();
    let mut events: VecDeque<_> = base
        .maritime_events
        .iter()
        .filter(|e| e.purpose != VoyagePurpose::Siege)
        .copied()
        .collect();
    if all_v > MAX_VOYAGES
        || all_e > MAX_MARITIME_EVENTS
        || voyages.len() + extra_v != all_v
        || events.len() + extra_e != all_e
    {
        return Err(Fault::Bounds);
    }
    let mut last = None;
    for _ in 0..extra_v {
        let [index] = take(&mut bytes)?;
        let i = usize::from(index);
        if i > voyages.len() || last.is_some_and(|lower| i <= lower) {
            return Err(Fault::Route);
        }
        last = Some(i);
        let origin = u32::from_le_bytes(take(&mut bytes)?);
        let destination = u32::from_le_bytes(take(&mut bytes)?);
        let passenger = u32::from_le_bytes(take(&mut bytes)?);
        let [phase, cursor, blocked, len] = take(&mut bytes)?;
        let phase = match phase {
            0 => VoyagePhase::Outbound,
            1 => VoyagePhase::Returning,
            _ => return Err(Fault::Route),
        };
        let (cursor, len) = (usize::from(cursor), usize::from(len));
        let source = base.index(origin).ok_or(Fault::Route)?;
        let target = base.index(destination).ok_or(Fault::Route)?;
        let from = base.towns[source];
        let to = base.towns[target];
        let crew = base
            .workers
            .iter()
            .find(|w| w.id == passenger && w.town == origin && w.hp > 0)
            .ok_or(Fault::Route)?;
        if origin == destination
            || !(3..=MAX_SEA_STEPS as usize + 1).contains(&len)
            || cursor >= len
            || (phase == VoyagePhase::Outbound && cursor == len - 1)
            || voyages.iter().any(|v| {
                v.passenger == passenger
                    || [v.origin, v.destination].contains(&origin)
                    || [v.origin, v.destination].contains(&destination)
            })
        {
            return Err(Fault::Route);
        }
        let mut seen = BTreeSet::new();
        let mut route = Vec::with_capacity(len);
        for _ in 0..len {
            let x = u16::from_le_bytes(take(&mut bytes)?);
            let y = u16::from_le_bytes(take(&mut bytes)?);
            if x >= base.side
                || y >= base.side
                || !seen.insert((x, y))
                || route.last().is_some_and(|&p| distance(p, (x, y)) != 1)
            {
                return Err(Fault::Route);
            }
            route.push((x, y));
        }
        let position = route[cursor];
        if route.first() != Some(&(from.x, from.y))
            || route.last() != Some(&(to.x, to.y))
            || position != (crew.x, crew.y)
        {
            return Err(Fault::Route);
        }
        // Do not rerun route search here: grounded, blocked and returning
        // ships are accepted owner states even after terrain changes.
        voyages.insert(
            i,
            Voyage {
                purpose: VoyagePurpose::Siege,
                cargo_food: 0,
                origin,
                destination,
                passenger,
                position,
                phase,
                route,
                cursor,
                blocked,
            },
        );
    }
    let mut last = None;
    for _ in 0..extra_e {
        let [index] = take(&mut bytes)?;
        let i = usize::from(index);
        if i > events.len() || last.is_some_and(|lower| i <= lower) {
            return Err(Fault::Receipt);
        }
        last = Some(i);
        let tick = u64::from_le_bytes(take(&mut bytes)?);
        let origin = u32::from_le_bytes(take(&mut bytes)?);
        let destination = u32::from_le_bytes(take(&mut bytes)?);
        let passenger = u32::from_le_bytes(take(&mut bytes)?);
        let [kind] = take(&mut bytes)?;
        let kind = match kind {
            0 => MaritimeKind::Launched,
            1 => MaritimeKind::Blocked,
            2 => MaritimeKind::TurningBack,
            3 => MaritimeKind::Arrived,
            4 => MaritimeKind::Returned,
            7 => MaritimeKind::FortBreached,
            8 => MaritimeKind::Lost,
            _ => return Err(Fault::Receipt),
        };
        let value = u16::from_le_bytes(take(&mut bytes)?);
        let from = base.index(origin).ok_or(Fault::Receipt)?;
        let origin_attack = base.towns[from].culture.traits().attack;
        let expected = if kind == MaritimeKind::Arrived {
            origin_attack.saturating_mul(2).saturating_add(34)
        } else {
            0
        };
        if tick > base.tick
            || origin == destination
            || base.index(destination).is_none()
            || passenger == 0
            || passenger >= base.next_id
            || value != expected
        {
            return Err(Fault::Receipt);
        }
        events.insert(
            i,
            MaritimeEvent {
                purpose: VoyagePurpose::Siege,
                cargo_food: value,
                tick,
                origin,
                destination,
                passenger,
                kind,
            },
        );
    }
    if !bytes.is_empty()
        || events
            .iter()
            .zip(events.iter().skip(1))
            .any(|(a, b)| a.tick > b.tick)
    {
        return Err(Fault::Bounds);
    }
    Ok((voyages, events))
}

pub(super) fn transplant(bytes: &[u8], base: &mut Civilizations) -> Result<(), Fault> {
    let (voyages, events) = decode(bytes, base)?;
    base.voyages = voyages;
    base.maritime_events = events;
    Ok(())
}

#[test]
fn paid_siege_reopens_live_and_terminal_custody_without_charging_twice() {
    let ground = |x, y| {
        Some(EntropyCell {
            material: EntropyMaterial::Soil,
            soil_moisture_mu: 300,
            water_mu: u32::from(y == 16 && (11..=15).contains(&x)) * 400,
            ..Default::default()
        })
    };
    let setup = || {
        let mut c = Civilizations::new_with_ruleset(77, 32, Ruleset::V020);
        assert_eq!(c.found(Culture::Emberborn, 10, 16, ground), Some(1));
        assert_eq!(c.found(Culture::Verdant, 16, 16, ground), Some(2));
        // Controlled treasury/war inputs; actual native owner validates,
        // debits, moves and emits events. No ship or cursor is forged.
        c.towns[0].wood = 20;
        c.towns[0].stone = 20;
        c.towns[0].food = 80;
        c.towns[1].food = 80;
        c.towns[1].wood = FORT_WOOD_COST;
        c.towns[1].stone = FORT_STONE_COST;
        c.build_fort(2, ground).unwrap();
        c.relations[0][1] = Relation::War;
        c.relations[1][0] = Relation::War;
        c.grievances[0][1] = 80;
        c.grievances[1][0] = 80;
        c.launch_siege(1, 2, ground).unwrap();
        assert_eq!(
            (c.towns[0].food, c.towns[0].wood, c.towns[0].stone),
            (80 - SIEGE_FOOD, 20 - SIEGE_WOOD, 20 - SIEGE_STONE)
        );
        c.step(1, ground);
        assert_eq!(c.voyages[0].cursor, 1);
        c
    };
    let mut live = setup();
    let mut prepared_base = setup();
    let bytes = capture(&live).unwrap();
    let crew = live.voyages[0].passenger;
    // A modern base owner is still future work. This figure strips only
    // the owners under test and keeps the independently generated base.
    prepared_base.voyages.clear();
    prepared_base.maritime_events.clear();
    let before = prepared_base.state_hash();
    for (at, bad) in [
        (4, 1),
        (18, 1),
        (HEADER + 13, 9),
        (HEADER + 14, 99),
        (HEADER + 17, 1),
    ] {
        let mut corrupt = bytes.clone();
        corrupt[at] = bad;
        assert!(transplant(&corrupt, &mut prepared_base).is_err());
        assert_eq!(prepared_base.state_hash(), before);
    }
    assert!(transplant(&bytes[..bytes.len() - 1], &mut prepared_base).is_err());
    transplant(&bytes, &mut prepared_base).unwrap();
    assert_eq!(capture(&prepared_base).unwrap(), bytes);
    assert_eq!(prepared_base.state_hash(), live.state_hash());
    for tick in 2..=16 {
        live.step(tick, ground);
        prepared_base.step(tick, ground);
        assert_eq!(capture(&prepared_base).unwrap(), capture(&live).unwrap());
        assert_eq!(prepared_base.state_hash(), live.state_hash());
        assert_eq!(prepared_base.workers(), live.workers());
        assert_eq!(prepared_base.towns(), live.towns());
    }
    assert!(live
        .maritime_events()
        .any(|e| e.passenger == crew
            && matches!(e.kind, MaritimeKind::Returned | MaritimeKind::Lost)));
    assert!(live.fort_hp(2) < FORT_MAX_HP);
    let terminal = capture(&live).unwrap();
    prepared_base.maritime_events.clear();
    transplant(&terminal, &mut prepared_base).unwrap();
    assert_eq!(capture(&prepared_base).unwrap(), terminal);
    assert_eq!(prepared_base.state_hash(), live.state_hash());
}
