//! Journal-owned preparation and commit for one selected native dormant grove.
use super::*;
use eidolith::entropy::{EdgePolicy, EntropyGeometry, EntropyWorld};

const MIN_AGE: u16 = 8;
const MIN_HEALTH: u8 = 80;
pub(crate) const VEGETATION_COST: u16 = 40;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AwakenReject {
    Missing,
    Mismatch,
    Stale,
    Site,
    NotReady,
    Stock,
    Card,
}

#[derive(Debug)]
pub(crate) struct Plan {
    tick: u64,
    side: u16,
    actor: FieldSpecimen,
    before: EntropyCell,
    after: EntropyCell,
    next_card: [u8; CARD_BYTES],
    next_organism: ExpressedOrganism,
}

fn aligned(owner: &FieldSpecimens, terrain: &EntropyWorld) -> bool {
    terrain.dimensions() == (i32::from(owner.side), i32::from(owner.side))
        && terrain.geometry() == EntropyGeometry::TopDownPlanar
        && terrain.edge_policy() == EdgePolicy::ClosedReflective
        && terrain.tick() == owner.tick
}

impl FieldSpecimens {
    pub(crate) fn stage_awakening(&self, terrain: &EntropyWorld, id: u64, at: Tile) -> Result<Plan, AwakenReject> {
        if !aligned(self, terrain) {
            return Err(AwakenReject::Mismatch);
        }
        let actor = self.entries.get(&id).ok_or(AwakenReject::Missing)?;
        if actor.tile() != at
            || actor.entry.kingdom != KingdomId::VerdantWoodlands
            || actor.entry.plan != BodyPlan::BotanicalAmbulatory
            || actor.organism.blueprint.stage != DevelopmentalStage::Dormant
        {
            return Err(AwakenReject::Mismatch);
        }
        let [x, y] = [i32::from(at.0), i32::from(at.1)];
        let before = terrain.get_cell(x, y).ok_or(AwakenReject::Site)?;
        let model = admit(actor.entry, &actor.organism).map_err(|_| AwakenReject::Card)?;
        if !model.habitat.admits(before) || before.ice_mu != 0 {
            return Err(AwakenReject::Site);
        }
        if actor.age_ticks < MIN_AGE || actor.health < MIN_HEALTH || actor.moved_last {
            return Err(AwakenReject::NotReady);
        }
        let mut after = before;
        after.vegetation_mu = before
            .vegetation_mu
            .checked_sub(VEGETATION_COST)
            .ok_or(AwakenReject::Stock)?;
        if !model.habitat.admits(after) {
            return Err(AwakenReject::Stock);
        }
        let mut bp = actor.organism.blueprint.clone();
        bp.stage = DevelopmentalStage::MatureAdult;
        let card = TraitCard::from_blueprint(&bp).map_err(|_| AwakenReject::Card)?;
        let organism = card.express();
        if admit(actor.entry, &organism).map(|p| p.motion) != Ok(FieldMotion::Ground) {
            return Err(AwakenReject::Card);
        }
        Ok(Plan {
            tick: self.tick,
            side: self.side,
            actor: actor.clone(),
            before,
            after,
            next_card: card.export_eth1(),
            next_organism: organism,
        })
    }

    pub(crate) fn commit_awakening(&mut self, terrain: &mut EntropyWorld, plan: Plan) -> Result<(), AwakenReject> {
        if !aligned(self, terrain) || self.tick != plan.tick || self.side != plan.side {
            return Err(AwakenReject::Stale);
        }
        let Some(actor) = self.entries.get_mut(&plan.actor.id) else {
            return Err(AwakenReject::Stale);
        };
        let [x, y] = [i32::from(plan.actor.x), i32::from(plan.actor.y)];
        if *actor != plan.actor || terrain.get_cell(x, y) != Some(plan.before) {
            return Err(AwakenReject::Stale);
        }
        // These are disjoint authority owners. Once checked, native set_cell
        // can only fail before writing (bounds), and actor installation is
        // infallible. Never try rollback by setting terrain twice.
        terrain
            .set_cell(x, y, plan.after)
            .map_err(|_| AwakenReject::Site)?;
        actor.card = plan.next_card;
        actor.organism = plan.next_organism;
        Ok(())
    }
}

#[test]
fn native_awakening_preserves_exact_actor_and_cold_afs1_with_paid_owner_state() {
    use crate::specimen_studio::author;
    use eidolith::entropy::EntropyMaterial;
    let mut terrain = EntropyWorld::new(
        32,
        32,
        EntropyGeometry::TopDownPlanar,
        EdgePolicy::ClosedReflective,
        64,
    )
    .unwrap();
    let legal = EntropyCell {
        material: EntropyMaterial::Soil,
        temp_d10: 190,
        vegetation_mu: 240,
        ..Default::default()
    };
    let at = (8, 8);
    for (x, y) in [(8, 8), (8, 9), (9, 8)] {
        terrain.set_cell(x, y, legal).unwrap();
    }
    let mut fields = FieldSpecimens::new(32, 0).unwrap();
    let entry = CatalogEntry {
        kingdom: KingdomId::VerdantWoodlands,
        plan: BodyPlan::BotanicalAmbulatory,
    };
    let card = author(4507, 97, entry, DevelopmentalStage::Dormant)
        .unwrap()
        .card;
    let get = |surface: &EntropyWorld, x, y| surface.get_cell(i32::from(x), i32::from(y));
    let id = fields
        .deploy(
            entry,
            &card.export_eth1(),
            at.0,
            at.1,
            |x, y| get(&terrain, x, y),
            |_, _| false,
        )
        .unwrap();
    assert_eq!(
        fields.stage_awakening(&terrain, id, at).unwrap_err(),
        AwakenReject::NotReady
    );
    for tick in 1..=u64::from(MIN_AGE) {
        terrain.step_tick(None).unwrap();
        terrain.set_cell(8, 8, legal).unwrap();
        fields
            .step(tick, |x, y| get(&terrain, x, y), |_, _| false)
            .unwrap();
    }
    let original = fields.get(id).unwrap().clone();
    assert_eq!(original.motion(), FieldMotion::Rooted);
    assert_eq!(
        fields.stage_awakening(&terrain, id, (9, 8)).unwrap_err(),
        AwakenReject::Mismatch
    );
    let stage = fields.stage_awakening(&terrain, id, at).unwrap();
    // True native same-tick competing edit; staging must not overwrite it.
    let flooded = EntropyCell {
        water_mu: 200,
        ..legal
    };
    terrain.set_cell(8, 8, flooded).unwrap();
    let terrain_before_reject = terrain.encode_ent1().unwrap();
    let field_before_reject = fields.encode();
    assert_eq!(
        fields.commit_awakening(&mut terrain, stage),
        Err(AwakenReject::Stale)
    );
    assert_eq!(terrain.encode_ent1().unwrap(), terrain_before_reject);
    assert_eq!(fields.encode(), field_before_reject);
    assert_eq!(
        fields.stage_awakening(&terrain, id, at).unwrap_err(),
        AwakenReject::Site
    );

    terrain
        .set_cell(
            8,
            8,
            EntropyCell {
                vegetation_mu: 219,
                ..legal
            },
        )
        .unwrap();
    assert_eq!(
        fields.stage_awakening(&terrain, id, at).unwrap_err(),
        AwakenReject::Stock
    );
    terrain.set_cell(8, 8, legal).unwrap();
    let stage = fields.stage_awakening(&terrain, id, at).unwrap();
    let other_stage = fields.stage_awakening(&terrain, id, at).unwrap();
    fields.commit_awakening(&mut terrain, stage).unwrap();
    let after_payment = terrain.encode_ent1().unwrap();
    let after_actor = fields.encode();
    assert_eq!(
        fields.commit_awakening(&mut terrain, other_stage),
        Err(AwakenReject::Stale)
    );
    assert_eq!(terrain.encode_ent1().unwrap(), after_payment);
    assert_eq!(fields.encode(), after_actor);
    assert_eq!(
        terrain.get_cell(8, 8),
        Some(EntropyCell {
            vegetation_mu: 200,
            ..legal
        })
    );
    let adult = fields.get(id).unwrap();
    assert_eq!(
        (adult.tile(), adult.health(), adult.age_ticks()),
        (original.tile(), original.health(), original.age_ticks())
    );
    assert_eq!(adult.id(), original.id());
    assert_eq!(adult.motion(), FieldMotion::Ground);
    let mut same_bp = adult.organism.blueprint.clone();
    same_bp.stage = DevelopmentalStage::Dormant;
    assert_eq!(same_bp.to_compact_bytes(), *original.card());
    assert!(adult.organism.body_scale > original.organism.body_scale);

    let mut cold = FieldSpecimens::decode(&after_actor, 32, terrain.tick()).unwrap();
    let mut cold_terrain = EntropyWorld::decode_ent1(&after_payment).unwrap();
    assert_eq!(cold.get(id), fields.get(id));
    assert_eq!(cold.encode(), after_actor);
    let t = terrain.tick() + 1;
    terrain.step_tick(None).unwrap();
    cold_terrain.step_tick(None).unwrap();
    assert_eq!(
        fields
            .step(t, |x, y| get(&terrain, x, y), |_, _| false)
            .unwrap(),
        cold.step(t, |x, y| get(&cold_terrain, x, y), |_, _| false)
            .unwrap()
    );
    assert_eq!(cold.encode(), fields.encode());
    assert_eq!(
        cold_terrain.encode_ent1().unwrap(),
        terrain.encode_ent1().unwrap()
    );
}
