//! Detached V020 civic-owner section proof. Not accepted by ACS/ACP/CIV;
//! no partial V020 World restore and no legacy checkpoint changes.
use super::{
    CivicDecision, CivicDecisionKind, Civilizations, ConstructionSite, DisputeCause, Relation,
    FORT_MAX_HP, MAX_DECISIONS, MAX_TOWNS,
};
use crate::{checkpoint_sections::supports_stage_side, Ruleset};
use std::collections::VecDeque;

const HEADER: usize = 25;
const ROW: usize = 15;
const PAIRS: usize = MAX_TOWNS * (MAX_TOWNS - 1) / 2;
const DECISION: usize = 25;
pub(super) const MAX_BYTES: usize = HEADER + ROW * MAX_TOWNS + PAIRS + DECISION * MAX_DECISIONS;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Failure {
    Bounds,
    Binding,
    Shape,
    Town,
    Fort,
    Construction,
    Cause,
    Decision,
}

#[derive(Debug, PartialEq, Eq)]
struct Extension {
    // Exact base-owner binding is checked on read; this does not authenticate
    // a staged world or prove the underlying debit, workers or active owners.
    fort_hp: [u16; MAX_TOWNS],
    construction: [Option<ConstructionSite>; MAX_TOWNS],
    causes: [[Option<DisputeCause>; MAX_TOWNS]; MAX_TOWNS],
    decisions: VecDeque<CivicDecision>,
}

fn eligible(civ: &Civilizations) -> Result<(), Failure> {
    if civ.ruleset != Ruleset::V020
        || !supports_stage_side(civ.side)
        || civ.tick == u64::MAX
        || civ.towns.len() > MAX_TOWNS
    {
        return Err(Failure::Binding);
    }
    Ok(())
}

pub(super) fn capture(civ: &Civilizations) -> Result<Vec<u8>, Failure> {
    eligible(civ)?;
    let town_count = civ.towns.len();
    if civ.decisions.len() > MAX_DECISIONS
        || civ.fort_hp[town_count..].iter().any(|hp| *hp != 0)
        || civ.construction[town_count..].iter().any(Option::is_some)
    {
        return Err(Failure::Bounds);
    }
    let mut bytes = Vec::with_capacity(MAX_BYTES);
    bytes.extend(b"CVX1");
    bytes.extend(civ.seed.to_le_bytes());
    bytes.extend(civ.side.to_le_bytes());
    bytes.extend(civ.tick.to_le_bytes());
    bytes.extend([
        Ruleset::V020 as u8,
        town_count as u8,
        civ.decisions.len() as u8,
    ]);
    for (i, town) in civ.towns.iter().enumerate() {
        bytes.extend(town.x.to_le_bytes());
        bytes.extend(town.y.to_le_bytes());
        bytes.extend([town.culture as u8, town.houses]);
        bytes.extend(civ.fort_hp[i].to_le_bytes());
        if let Some(site) = civ.construction[i] {
            bytes.extend([site.target_houses, site.progress, site.required]);
            bytes.extend(site.wood_paid.to_le_bytes());
            bytes.extend(site.stone_paid.to_le_bytes());
        } else {
            bytes.extend([0; 7]);
        }
    }
    for i in 0..MAX_TOWNS {
        for k in i..MAX_TOWNS {
            let cause = civ.dispute_causes[i][k];
            if cause != civ.dispute_causes[k][i] || (cause.is_some() && (i == k || k >= town_count))
            {
                return Err(Failure::Cause);
            }
            if i < k && k < town_count {
                bytes.push(cause.map_or(0, |v| v as u8));
            }
        }
    }
    for d in &civ.decisions {
        bytes.extend(d.tick.to_le_bytes());
        bytes.extend(d.town.to_le_bytes());
        bytes.extend(d.other.to_le_bytes());
        bytes.push(d.kind as u8);
        bytes.extend(d.actor_id.to_le_bytes());
        bytes.extend(d.value.to_le_bytes());
    }
    decode(&bytes, civ)?;
    Ok(bytes)
}

fn take<const N: usize>(bytes: &mut &[u8]) -> Result<[u8; N], Failure> {
    if bytes.len() < N {
        return Err(Failure::Bounds);
    }
    let (head, rest) = bytes.split_at(N);
    *bytes = rest;
    head.try_into().map_err(|_| Failure::Bounds)
}

const KINDS: [CivicDecisionKind; 12] = [
    CivicDecisionKind::CommissionedBuild,
    CivicDecisionKind::CompletedHouse,
    CivicDecisionKind::CompletedWorkshop,
    CivicDecisionKind::FortifiedHarbor,
    CivicDecisionKind::DispatchedCaravan,
    CivicDecisionKind::DispatchedVoyage,
    CivicDecisionKind::DispatchedSiege,
    CivicDecisionKind::DeclaredDispute,
    CivicDecisionKind::SignedAlliance,
    CivicDecisionKind::SignedTruce,
    CivicDecisionKind::FortBreached,
    CivicDecisionKind::RationedStores,
];

fn decode(mut bytes: &[u8], civ: &Civilizations) -> Result<Extension, Failure> {
    eligible(civ)?;
    let len = bytes.len();
    if !(HEADER..=MAX_BYTES).contains(&len) || take::<4>(&mut bytes)? != *b"CVX1" {
        return Err(Failure::Bounds);
    }
    if u64::from_le_bytes(take(&mut bytes)?) != civ.seed
        || u16::from_le_bytes(take(&mut bytes)?) != civ.side
        || u64::from_le_bytes(take(&mut bytes)?) != civ.tick
    {
        return Err(Failure::Binding);
    }
    let [ruleset, town_count, decisions] = take(&mut bytes)?;
    let n = usize::from(town_count);
    let d = usize::from(decisions);
    if ruleset != Ruleset::V020 as u8 || n != civ.towns.len() || d > MAX_DECISIONS {
        return Err(Failure::Binding);
    }
    if len != HEADER + ROW * n + n * n.saturating_sub(1) / 2 + DECISION * d {
        return Err(Failure::Shape);
    }
    let mut out = Extension {
        fort_hp: [0; MAX_TOWNS],
        construction: [None; MAX_TOWNS],
        causes: [[None; MAX_TOWNS]; MAX_TOWNS],
        decisions: VecDeque::with_capacity(d),
    };
    for (i, town) in civ.towns.iter().enumerate() {
        let x = u16::from_le_bytes(take(&mut bytes)?);
        let y = u16::from_le_bytes(take(&mut bytes)?);
        let [culture, houses] = take(&mut bytes)?;
        if (x, y, culture, houses) != (town.x, town.y, town.culture as u8, town.houses) {
            return Err(Failure::Town);
        }
        let hp = u16::from_le_bytes(take(&mut bytes)?);
        if hp > FORT_MAX_HP || (hp > 0) != civ.fortified[i] {
            return Err(Failure::Fort);
        }
        out.fort_hp[i] = hp;
        let [target_houses, progress, required] = take(&mut bytes)?;
        let wood_paid = u16::from_le_bytes(take(&mut bytes)?);
        let stone_paid = u16::from_le_bytes(take(&mut bytes)?);
        if target_houses == 0 {
            if (progress, required, wood_paid, stone_paid) != (0, 0, 0, 0) {
                return Err(Failure::Construction);
            }
        } else {
            if !(2..4).contains(&town.houses)
                || target_houses != town.houses + 1
                || required != ConstructionSite::REQUIRED_WORK
                || progress >= required
                || (wood_paid, stone_paid) != town.culture.house_recipe_for(town.houses)
            {
                return Err(Failure::Construction);
            }
            out.construction[i] = Some(ConstructionSite {
                target_houses,
                progress,
                required,
                wood_paid,
                stone_paid,
            });
        }
    }
    for i in 0..n {
        for k in i + 1..n {
            let [code] = take(&mut bytes)?;
            let cause = if code == 0 {
                None
            } else {
                Some(DisputeCause::from_code(u32::from(code)).ok_or(Failure::Cause)?)
            };
            if cause.is_some()
                && (civ.relations[i][k] != Relation::War || civ.relations[k][i] != Relation::War)
            {
                return Err(Failure::Cause);
            }
            out.causes[i][k] = cause;
            out.causes[k][i] = cause;
        }
    }
    let mut last_tick = 0;
    for _ in 0..d {
        let tick = u64::from_le_bytes(take(&mut bytes)?);
        let town = u32::from_le_bytes(take(&mut bytes)?);
        let other = u32::from_le_bytes(take(&mut bytes)?);
        let [kind] = take(&mut bytes)?;
        let kind = kind
            .checked_sub(1)
            .and_then(|k| KINDS.get(usize::from(k)))
            .copied()
            .ok_or(Failure::Decision)?;
        let actor_id = u32::from_le_bytes(take(&mut bytes)?);
        let value = u32::from_le_bytes(take(&mut bytes)?);
        // Historical actors can be dead or migrated; IDs remain allocated.
        if tick < last_tick
            || tick > civ.tick
            || civ.index(town).is_none()
            || (other != 0 && (other == town || civ.index(other).is_none()))
            || actor_id >= civ.next_id
        {
            return Err(Failure::Decision);
        }
        out.decisions.push_back(CivicDecision {
            tick,
            town,
            other,
            kind,
            actor_id,
            value,
        });
        last_tick = tick;
    }
    Ok(out)
}

/// Detached reconstruction only. Cannot be called by production.
pub(super) fn install_fixture(bytes: &[u8], civ: &mut Civilizations) -> Result<(), Failure> {
    let staged = decode(bytes, civ)?;
    civ.fort_hp = staged.fort_hp.to_vec();
    civ.construction = staged.construction.to_vec();
    civ.dispute_causes = staged.causes.into_iter().map(|row| row.to_vec()).collect();
    civ.decisions = staged.decisions;
    Ok(())
}

#[test]
fn typed_civic_v020_history_rebuilds_the_same_native_state_and_continuation() {
    use super::{Culture, Decree};
    use eidolith::entropy::{EntropyCell, EntropyMaterial};
    let ground = |_: u16, _: u16| {
        Some(EntropyCell {
            material: EntropyMaterial::Soil,
            ..Default::default()
        })
    };
    let setup = || {
        let mut civ = Civilizations::new_with_ruleset(127, 128, Ruleset::V020);
        assert_eq!(civ.found(Culture::Verdant, 8, 8, ground), Some(1));
        assert_eq!(civ.found(Culture::Stonekin, 20, 8, ground), Some(2));
        assert_eq!(civ.decree(1, 2, Decree::Alliance), Ok(()));
        civ
    };
    let mut live = setup();
    let mut cold_base = setup();
    // Codec branch fixtures supply exact owner state for the three field
    // shapes not synthesized by the real diplomatic action above.
    for civ in [&mut live, &mut cold_base] {
        civ.towns[0].houses = 2;
        civ.fortified[0] = true;
        civ.relations[0][1] = Relation::War;
        civ.relations[1][0] = Relation::War;
        civ.accords[0][1] = super::Accord::None;
        civ.accords[1][0] = super::Accord::None;
    }
    live.fort_hp[0] = 61;
    live.construction[0] = Some(ConstructionSite {
        target_houses: 3,
        progress: 1,
        required: 3,
        wood_paid: 16,
        stone_paid: 6,
    });
    live.dispute_causes[0][1] = Some(DisputeCause::ContestedBorder);
    live.dispute_causes[1][0] = Some(DisputeCause::ContestedBorder);
    cold_base.fort_hp[0] = FORT_MAX_HP;
    cold_base.decisions.clear();
    let bytes = capture(&live).unwrap();
    assert_ne!(live.state_hash(), cold_base.state_hash());
    let unmodified = cold_base.state_hash();
    for (at, bad, failure) in [
        (22, 0, Failure::Binding),
        (HEADER + 5, 1, Failure::Town),
        (HEADER + 6, 101, Failure::Fort),
        (HEADER + 10, 4, Failure::Construction),
        (HEADER + 2 * ROW, 255, Failure::Cause),
        (HEADER + 2 * ROW + 1 + 16, 255, Failure::Decision),
    ] {
        let mut damaged = bytes.clone();
        damaged[at] = bad;
        assert_eq!(install_fixture(&damaged, &mut cold_base), Err(failure));
        assert_eq!(cold_base.state_hash(), unmodified);
    }
    assert_eq!(
        install_fixture(&bytes[..bytes.len() - 1], &mut cold_base),
        Err(Failure::Shape)
    );
    install_fixture(&bytes, &mut cold_base).unwrap();
    assert_eq!(capture(&cold_base).unwrap(), bytes);
    assert_eq!(live.state_hash(), cold_base.state_hash());
    for tick in 1..=12 {
        live.step(tick, ground);
        cold_base.step(tick, ground);
        assert_eq!(capture(&live).unwrap(), capture(&cold_base).unwrap());
        assert_eq!(live.state_hash(), cold_base.state_hash());
        assert_eq!(live.workers(), cold_base.workers());
        assert_eq!(live.towns(), cold_base.towns());
    }
    assert_eq!(live.towns()[0].houses, 3);
}
