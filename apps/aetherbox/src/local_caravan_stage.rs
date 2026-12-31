//! Same-process test pilot for civic authority and its connected map owners. Its authoritative inputs are a live
//! World and the original portable Journal. It cannot create a World,
//! import raw CVC1, skip ABJ qualification, or enable the Android cache.
use super::{CaravanCheckpointError, CaravanProof, CivicCheckpointError, Civilizations};
use crate::{
    checkpoint_sections::Binding,
    civilizations::CivicHistoryError,
    footbridges::Footbridges,
    journal::{Journal, JournalError},
    road_traffic::RoadTraffic,
    Preset, World, WorldError,
};

#[derive(Debug)]
enum LocalCivicError {
    Binding,
    Diverged,
    MapOwners,
    Caravan(CaravanCheckpointError),
    Civic(CivicCheckpointError),
    Flight(CivicHistoryError),
    Journal(JournalError),
    World(WorldError),
}

impl std::fmt::Display for LocalCivicError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Caravan(e) => write!(f, "caravan authority: {e}"),
            Self::Civic(e) => write!(f, "civic substrate: {e:?}"),
            Self::Flight(e) => write!(f, "civic flight history: {e}"),
            Self::Journal(e) => write!(f, "portable journal: {e}"),
            Self::World(e) => write!(f, "native world: {e}"),
            other => write!(f, "{other:?}"),
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
struct CaravanMapOwners {
    trails: Option<RoadTraffic>,
    bridges: Option<Footbridges>,
    links: std::collections::BTreeMap<u32, u32>,
}

impl CaravanMapOwners {
    fn capture(world: &World) -> Result<Self, LocalCivicError> {
        let bad = LocalCivicError::MapOwners;
        let trails = world
            .road_trails()
            .map(|trails| {
                let encoded = trails.encode();
                let cold = RoadTraffic::decode(world.side(), &encoded).map_err(|_| bad)?;
                if cold.encode() != encoded
                    || cold.edges().next().is_none()
                    || cold.edges().any(|edge| edge.last_tick > world.tick())
                {
                    return Err(LocalCivicError::MapOwners);
                }
                Ok(cold)
            })
            .transpose()?;
        let bridges = world
            .footbridges()
            .map(|bridges| {
                let encoded = bridges.encode();
                let cold = Footbridges::decode(world.side(), &encoded)
                    .map_err(|_| LocalCivicError::MapOwners)?;
                if cold.encode() != encoded
                    || !cold.bridges().iter().all(|b| {
                        world
                            .civilizations()
                            .towns()
                            .iter()
                            .any(|t| t.id == b.spec.town)
                    })
                {
                    return Err(LocalCivicError::MapOwners);
                }
                Ok(cold)
            })
            .transpose()?;
        let result = Self {
            trails,
            bridges,
            links: world.bridged_caravans.clone(),
        };
        result.check_links(world.civilizations())?;
        Ok(result)
    }

    fn check_links(&self, civic: &Civilizations) -> Result<(), LocalCivicError> {
        for (&crew_route, &bridge_id) in &self.links {
            let caravan = civic
                .caravans()
                .iter()
                .find(|c| c.id == crew_route)
                .ok_or(LocalCivicError::MapOwners)?;
            let bridge = self
                .bridges
                .as_ref()
                .and_then(|decks| decks.bridges().iter().find(|deck| deck.id == bridge_id))
                .ok_or(LocalCivicError::MapOwners)?;
            let [a, b] = bridge.banks().ok_or(LocalCivicError::MapOwners)?;
            let deck = bridge.spec.wet;
            if !caravan
                .route()
                .windows(3)
                .any(|w| w == [a, deck, b] || w == [b, deck, a])
            {
                return Err(LocalCivicError::MapOwners);
            }
        }
        Ok(())
    }
}

struct DetachedCaravanOwners {
    civic: Civilizations,
    map: CaravanMapOwners,
}

struct LocalCivicStage {
    binding: Binding,
    preset: Preset,
    portable: Vec<u8>,
    flight: Vec<u8>,
    custody: CaravanProof,
    map: CaravanMapOwners,
}

impl LocalCivicStage {
    fn capture(world: &World, journal: &Journal) -> Result<Self, LocalCivicError> {
        let portable = journal.encode();
        let binding = Binding {
            side: world.side(),
            seed: world.seed(),
            tick: world.tick(),
        };
        let preset = world.preset;
        Self::check_binding(&portable, binding, preset)?;
        // At this test seam callers need not own both handles. A structural
        // binding does not prove they've supplied the matching same-tick
        // history. Establish equivalence against the existing ABJ oracle.
        // This experimental route is intentionally NOT a speedup.
        let (_, oracle) = Journal::reopen(&portable).map_err(LocalCivicError::Journal)?;
        if world.canonical_bytes().map_err(LocalCivicError::World)?
            != oracle.canonical_bytes().map_err(LocalCivicError::World)?
        {
            return Err(LocalCivicError::Diverged);
        }
        let civ = world.civilizations();
        let custody = CaravanProof::capture(civ).map_err(LocalCivicError::Caravan)?;
        let oracle_custody =
            CaravanProof::capture(oracle.civilizations()).map_err(LocalCivicError::Caravan)?;
        let flight = civ
            .encode_civic_flight_history()
            .map_err(LocalCivicError::Flight)?;
        if custody.substrate() != oracle_custody.substrate()
            || custody.payload() != oracle_custody.payload()
            || flight
                != oracle
                    .civilizations()
                    .encode_civic_flight_history()
                    .map_err(LocalCivicError::Flight)?
        {
            return Err(LocalCivicError::Diverged);
        }
        let map = CaravanMapOwners::capture(world)?;
        if map != CaravanMapOwners::capture(&oracle)? {
            return Err(LocalCivicError::Diverged);
        }
        Ok(Self {
            binding,
            preset,
            portable,
            flight,
            custody,
            map,
        })
    }

    fn install(self, exact_portable: &[u8]) -> Result<DetachedCaravanOwners, LocalCivicError> {
        if exact_portable != self.portable {
            return Err(LocalCivicError::Binding);
        }
        Self::check_binding(exact_portable, self.binding, self.preset)?;
        let mut staged = Civilizations::decode_civic_checkpoint(
            self.custody.substrate(),
            self.binding.seed,
            self.binding.side,
            self.binding.tick,
        )
        .map_err(LocalCivicError::Civic)?;
        staged
            .restore_civic_flight_history(&self.flight)
            .map_err(LocalCivicError::Flight)?;
        let payload = self.custody.payload().to_vec();
        self.custody
            .install(&mut staged, &payload)
            .map_err(LocalCivicError::Caravan)?;
        self.map.check_links(&staged)?;
        Ok(DetachedCaravanOwners {
            civic: staged,
            map: self.map,
        })
    }

    fn check_binding(
        portable: &[u8],
        binding: Binding,
        preset: Preset,
    ) -> Result<(), LocalCivicError> {
        let journal = Journal::describe(portable).map_err(LocalCivicError::Journal)?;
        if (
            journal.seed,
            journal.side,
            journal.terminal_tick,
            journal.preset,
        ) != (binding.seed, binding.side, binding.tick, preset)
        {
            return Err(LocalCivicError::Binding);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        civilizations::{CaravanEventKind, Cargo, Culture, Decree},
        journal::{Command, Receipt},
        staged_world_checkpoint::capture_staged_world,
        Tool,
    };
    use eidolith::entropy::EntropyMaterial;

    fn fixture() -> (World, Journal, u32) {
        fixture_route(false)
    }

    fn fixture_route(bridge: bool) -> (World, Journal, u32) {
        let seed = 4507;
        let mut world = World::new(seed, Preset::BoxWorld, 64).unwrap();
        let mut commands = Journal::new(seed, Preset::BoxWorld, 64).unwrap();
        for (x, id) in [(27, 1), (35, 2)] {
            assert_eq!(
                commands
                    .commit(
                        &mut world,
                        Command::Found {
                            x,
                            y: 30,
                            culture: Culture::Dawnfolk
                        }
                    )
                    .unwrap(),
                Receipt::Found(id)
            );
        }
        commands
            .commit(
                &mut world,
                Command::Decree {
                    a: 1,
                    b: 2,
                    kind: Decree::Alliance,
                },
            )
            .unwrap();
        let command = if bridge {
            use crate::{
                footbridges::{BridgeAxis, BridgeSpec},
                powers::{Direction, Intensity},
                tide_call::TideSpec,
            };
            commands
                .commit(
                    &mut world,
                    Command::Terrain {
                        x: 28,
                        y: 29,
                        tool: Tool::Rain,
                    },
                )
                .unwrap();
            commands
                .commit(
                    &mut world,
                    Command::Tide(TideSpec {
                        x: 28,
                        y: 29,
                        direction: Direction::South,
                        half_width: 0,
                        reach: 1,
                        intensity: Intensity::Gentle,
                    }),
                )
                .unwrap();
            let deck = BridgeSpec {
                town: 1,
                wet: (28, 30),
                axis: BridgeAxis::EastWest,
            };
            assert_eq!(
                commands
                    .commit(&mut world, Command::BuildFootbridge(deck))
                    .unwrap(),
                Receipt::FootbridgeBuilt(1)
            );
            Command::BridgeCaravan {
                origin: 1,
                destination: 2,
                bridge: 1,
            }
        } else {
            Command::LandCaravan {
                origin: 1,
                destination: 2,
            }
        };
        let Receipt::LandCaravan(id) = commands.commit(&mut world, command).unwrap() else {
            panic!("native caravan command did not launch");
        };
        (world, commands, id)
    }

    #[test]
    fn detached_civic_stage_matches_live_and_portable_at_outbound_inbound_and_terminal() {
        let (mut source, mut journal, id) = fixture();
        let initial_crew = source.civilizations().caravans()[0].crew;
        let mut saw = (false, false, false);
        for expected in [Some(Cargo::Timber), Some(Cargo::Stone), None] {
            while source.tick() < 3
                || source.civilizations().caravans().first().map(|r| r.cargo) != expected
            {
                assert!(
                    source.tick() < 64,
                    "scenario never entered requested paid cargo phase"
                );
                journal.advance(&mut source).unwrap();
            }
            let checkpoint = source.tick();
            let (portable, before) = (journal.encode(), source.canonical_bytes().unwrap());
            let stage = LocalCivicStage::capture(&source, &journal).unwrap();
            let staged = stage.install(&portable).unwrap().civic;
            let live = source.civilizations();
            assert_eq!(staged.state_hash(), live.state_hash());
            assert_eq!(staged.towns(), live.towns());
            assert_eq!(staged.workers(), live.workers());
            assert_eq!(staged.caravans(), live.caravans());
            assert_eq!(staged.civic_flight_count(), Some(checkpoint));
            assert!(staged
                .civic_flight_history()
                .eq(live.civic_flight_history()));
            assert!(staged.events().eq(live.events()));
            assert!(staged.leadership_events().eq(live.leadership_events()));
            assert!(staged.accord_events().eq(live.accord_events()));
            assert!(staged.maritime_events().eq(live.maritime_events()));
            assert!(staged.caravan_events().eq(live.caravan_events()));
            assert_eq!(staged.leader(1), live.leader(1));
            assert_eq!(source.canonical_bytes().unwrap(), before);
            assert_eq!(journal.encode(), portable);
            assert!(
                capture_staged_world(&source).is_err(),
                "public staged omission must still fail closed"
            );
            if let Some(route) = staged.caravans().first() {
                assert_eq!((route.id, route.crew), (id, initial_crew));
                match route.cargo {
                    Cargo::Timber => saw.0 = true,
                    Cargo::Stone => saw.1 = true,
                }
            } else {
                saw.2 = true;
                assert_eq!(
                    staged
                        .caravan_events()
                        .filter(|e| e.kind == CaravanEventKind::Returned)
                        .count(),
                    1
                );
                assert_eq!(
                    staged
                        .caravan_events()
                        .filter(|e| e.kind == CaravanEventKind::Exchanged)
                        .count(),
                    1
                );
            }
        }
        assert_eq!(saw, (true, true, true));
    }

    #[test]
    fn detached_bridge_crossing_keeps_exact_active_link_and_terminal_authentic_trails() {
        use crate::local_checkpoint_payload::capture_local_payload;
        let (mut source, mut journal, id) = fixture_route(true);
        let deck_edges = [((27, 30), (28, 30)), ((28, 30), (29, 30))];
        let watched = (28, 30);
        let crew = source.civilizations().caravans()[0].crew;
        let mut saw_active = false;
        for _ in 0..48 {
            journal.advance(&mut source).unwrap();
            let current = source.civilizations().caravans().first();
            if current.is_some_and(|c| c.position != watched && c.cargo != Cargo::Stone) {
                continue;
            }
            let portable = journal.encode();
            let before = source.canonical_bytes().unwrap();
            let frozen = LocalCivicStage::capture(&source, &journal).unwrap();
            let stage = frozen.install(&portable).unwrap();
            let (mut any_journal, mut test_host) = Journal::reopen(&portable).unwrap();
            // Only a test oracle builds the rest of this World via portable
            // replay; replace all four owners with detached exact evidence.
            test_host.civilizations = stage.civic;
            test_host.trails = stage.map.trails;
            test_host.bridges = stage.map.bridges;
            test_host.bridged_caravans = stage.map.links;
            assert_eq!(test_host.canonical_bytes().unwrap(), before);
            assert_eq!(
                test_host.civilizations().workers(),
                source.civilizations().workers()
            );
            assert!(capture_local_payload(&source, &journal).is_err());
            assert!(capture_local_payload(&test_host, &any_journal).is_err());
            match current {
                Some(c) => {
                    saw_active = true;
                    assert_eq!(test_host.bridged_caravans.get(&id), Some(&1));
                    assert_eq!((c.id, c.crew), (id, crew));
                    assert_eq!(current, test_host.civilizations().caravans().first());
                    if c.position == watched && c.cargo == Cargo::Timber {
                        let trail: Vec<_> = test_host.road_trails().unwrap().edges().collect();
                        assert_eq!(trail.len(), 1);
                        assert_eq!((trail[0].from, trail[0].to), deck_edges[0]);
                    }
                }
                None => {
                    assert!(saw_active && test_host.bridged_caravans.is_empty());
                    let trails = test_host.road_trails().unwrap();
                    for (from, to) in deck_edges {
                        let edge = trails
                            .edges()
                            .find(|e| (e.from, e.to) == (from, to))
                            .unwrap();
                        assert_eq!(edge.passes, 2);
                    }
                    assert!(test_host
                        .civilizations()
                        .caravan_events()
                        .any(|e| e.id == id && e.kind == CaravanEventKind::Returned));
                }
            }
            let mut second = Journal::reopen(&portable).unwrap();
            any_journal.advance(&mut test_host).unwrap();
            second.0.advance(&mut second.1).unwrap();
            assert_eq!(
                test_host.canonical_bytes().unwrap(),
                second.1.canonical_bytes().unwrap()
            );
            assert_eq!(
                test_host.road_trails().map(RoadTraffic::encode),
                second.1.road_trails().map(RoadTraffic::encode)
            );
            if current.is_none() {
                return;
            }
        }
        panic!("fixture did not complete an actual native bridge caravan");
    }

    #[test]
    fn same_tick_alternate_portable_history_cannot_authorize_capture_or_install() {
        let (source, journal, _) = fixture();
        let original = journal.encode();
        let (mut other_journal, mut other_world) = Journal::reopen(&original).unwrap();
        other_journal
            .commit(
                &mut other_world,
                Command::Terrain {
                    x: 63,
                    y: 63,
                    tool: Tool::Paint(EntropyMaterial::Stone),
                },
            )
            .unwrap();
        let other = other_journal.encode();
        assert_ne!(other, original);
        let before = source.canonical_bytes().unwrap();
        assert!(matches!(
            LocalCivicStage::capture(&source, &other_journal),
            Err(LocalCivicError::Diverged)
        ));
        let still = LocalCivicStage::capture(&source, &journal).unwrap();
        assert!(matches!(
            still.install(&other),
            Err(LocalCivicError::Binding)
        ));
        assert_eq!(source.canonical_bytes().unwrap(), before);
        assert_eq!(journal.encode(), original);
        let (_, oracle) = Journal::reopen(&original).unwrap();
        assert_eq!(oracle.canonical_bytes().unwrap(), before);
    }
}
