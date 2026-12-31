//! Detached council policy checkpoint proof. Not registered in ACS/ACP or
//! public saves. The optional ticket is only a nomination to walk home;
//! neither it nor a well-formed header approves worker custody or a debit.
use crate::{
    checkpoint_sections::{supports_stage_side, Binding},
    CivicRendezvous, World, CIVIC_RENDEZVOUS_TICKS,
};

const HEADER: usize = 24;
pub(crate) const MAX_BYTES: usize = HEADER + 16;
const COUNCIL_CADENCE: u64 = 32; // current native recipe; private CXP1 binds it

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum CivicPolicyError {
    Binding,
    Shape,
    Nominee,
    PaidHistory,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct CivicPolicy {
    binding: Binding,
    enabled: bool,
    pending: Option<CivicRendezvous>,
}

fn binding(w: &World) -> Binding {
    Binding {
        side: w.side(),
        seed: w.seed(),
        tick: w.tick(),
    }
}

impl CivicPolicy {
    pub(crate) fn capture(w: &World) -> Result<Option<Self>, CivicPolicyError> {
        if !w.civic_expansion_history {
            return if w.civic_expansion || w.civic_rendezvous.is_some() {
                Err(CivicPolicyError::Shape)
            } else {
                Ok(None)
            };
        }
        let owned = Self {
            binding: binding(w),
            enabled: w.civic_expansion,
            pending: w.civic_rendezvous,
        };
        owned.validate(w)?;
        Ok(Some(owned))
    }

    fn validate(&self, control: &World) -> Result<(), CivicPolicyError> {
        use CivicPolicyError::*;
        let expected = binding(control);
        if expected != self.binding
            || !supports_stage_side(expected.side)
            || expected.tick == u64::MAX
        {
            return Err(Binding);
        }
        // Retain this narrow fail-closed boundary until a separate typed
        // migrant owner and authoritative debit witness can be paired.
        if control.civilizations().has_migration_history() {
            return Err(PaidHistory);
        }
        let Some(r) = self.pending else {
            return Ok(());
        };
        let nominated_at = r
            .last_tick
            .checked_sub(CIVIC_RENDEZVOUS_TICKS)
            .ok_or(Shape)?;
        if !self.enabled
            || r.source == 0
            || r.worker == 0
            || nominated_at == 0
            || nominated_at % COUNCIL_CADENCE != 0
            || expected.tick < nominated_at
            || expected.tick >= r.last_tick
        {
            return Err(Shape);
        }
        let civ = control.civilizations();
        let town = civ
            .towns()
            .iter()
            .find(|t| t.id == r.source && t.residents > 0)
            .ok_or(Nominee)?;
        let who = civ
            .workers()
            .iter()
            .find(|w| w.id == r.worker && w.town == r.source && w.hp >= 70)
            .ok_or(Nominee)?;
        if (who.x, who.y) == (town.x, town.y)
            || control
                .farmhand(r.source)
                .is_some_and(|f| f.worker == r.worker)
            || civ
                .council_home_step(r.source, r.worker, |x, y| control.cell(x, y))
                .is_none()
        {
            return Err(Nominee);
        }
        Ok(())
    }

    pub(crate) fn encode(self) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(MAX_BYTES);
        bytes.extend_from_slice(b"CXP1");
        bytes.extend_from_slice(&self.binding.side.to_le_bytes());
        bytes.extend_from_slice(&self.binding.seed.to_le_bytes());
        bytes.extend_from_slice(&self.binding.tick.to_le_bytes());
        bytes.push(u8::from(self.enabled));
        bytes.push(u8::from(self.pending.is_some()));
        // Presence of this section marks historical use, even when disabled.
        if let Some(ticket) = self.pending {
            bytes.extend_from_slice(&ticket.source.to_le_bytes());
            bytes.extend_from_slice(&ticket.worker.to_le_bytes());
            bytes.extend_from_slice(&ticket.last_tick.to_le_bytes());
        }
        bytes
    }

    pub(crate) fn decode(bytes: &[u8], control: &World) -> Result<Self, CivicPolicyError> {
        use CivicPolicyError::*;
        if !matches!(bytes.len(), HEADER | MAX_BYTES) || &bytes[..4] != b"CXP1" {
            return Err(Shape);
        }
        let expected = binding(control);
        if bytes[4..6] != expected.side.to_le_bytes()
            || bytes[6..14] != expected.seed.to_le_bytes()
            || bytes[14..22] != expected.tick.to_le_bytes()
        {
            return Err(Binding);
        }
        let enabled = match bytes[22] {
            0 => false,
            1 => true,
            _ => return Err(Shape),
        };
        let pending = match (bytes[23], bytes.len()) {
            (0, HEADER) => None,
            (1, MAX_BYTES) => Some(CivicRendezvous {
                source: u32::from_le_bytes(bytes[24..28].try_into().expect("fixed ticket")),
                worker: u32::from_le_bytes(bytes[28..32].try_into().expect("fixed ticket")),
                last_tick: u64::from_le_bytes(bytes[32..40].try_into().expect("fixed ticket")),
            }),
            _ => return Err(Shape),
        };
        let decoded = Self {
            binding: expected,
            enabled,
            pending,
        };
        decoded.validate(control)?;
        if decoded.encode() != bytes {
            return Err(Shape);
        }
        Ok(decoded)
    }
}

#[cfg(test)]
use crate::{
    civilizations::{Culture, EventKind},
    journal::{Command, Journal, Receipt},
    Preset, Tool,
};
// Shared real-stock ABJ setup used by the already-qualified native council
// scenarios. Its child fixture resolves migrant_tools.rs in the same folder.
#[cfg(test)]
#[path = "../tests/support/migrant_fixture.rs"]
mod fixture;

#[cfg(test)]
mod tests {
    use super::*;
    use eidolith::entropy::EntropyMaterial;
    use fixture::{edit, prepared, HOME, SITE};

    fn real_nomination() -> (Journal, World) {
        let baseline = prepared().0.encode();
        for (rhythm, grade) in [(0u16, false), (0, true), (1, true), (2, true)] {
            let (mut j, mut w) = Journal::reopen(&baseline).unwrap();
            j.commit(&mut w, Command::SetCivicExpansion(true)).unwrap();
            while w.tick() < COUNCIL_CADENCE {
                let grade_now = grade && w.tick() + 1 == COUNCIL_CADENCE;
                let work_now = w.tick() % (2 + u64::from(rhythm)) == 0;
                for doing_grade in [true, false] {
                    if (doing_grade && !grade_now) || (!doing_grade && !work_now) {
                        continue;
                    }
                    for y in 13u16..=19 {
                        for x in 7u16..=13 {
                            if x.abs_diff(HOME.0) + y.abs_diff(HOME.1) > 3 {
                                continue;
                            }
                            if doing_grade {
                                while w.cell(x, y).unwrap().elevation_cm < 600 {
                                    edit(&mut j, &mut w, x, y, Tool::Raise);
                                }
                                while w.cell(x, y).unwrap().elevation_cm >= 720 {
                                    edit(&mut j, &mut w, x, y, Tool::Lower);
                                }
                            } else if (x, y) != HOME {
                                let mat = if rhythm == 2 && (x + y) % 3 == 0 {
                                    EntropyMaterial::Soil
                                } else {
                                    EntropyMaterial::Timber
                                };
                                edit(&mut j, &mut w, x, y, Tool::Paint(mat));
                            }
                        }
                    }
                }
                j.advance(&mut w).unwrap();
            }
            if w.civic_rendezvous.is_some() && w.migration_status().is_none() {
                return (j, w);
            }
        }
        panic!("public native council fixture did not issue an unpaid nomination");
    }

    #[test]
    fn disabled_and_never_used_keep_distinct_exact_256_policy_states() {
        let mut native = World::new_native_realm(4507, Preset::BoxWorld, 256).unwrap();
        assert_eq!(CivicPolicy::capture(&native).unwrap(), None);
        native.set_civic_expansion(true).unwrap();
        assert!(CivicPolicy::capture(&native).unwrap().unwrap().enabled);
        native.set_civic_expansion(false).unwrap();
        let frame = CivicPolicy::capture(&native).unwrap().unwrap();
        assert!(!frame.enabled);
        assert_eq!(frame.encode().len(), HEADER);
        assert_eq!(CivicPolicy::decode(&frame.encode(), &native), Ok(frame));
        assert!(crate::staged_world_checkpoint::capture_staged_world(&native).is_err());
        let wrong = World::new(4507, Preset::BoxWorld, 32).unwrap();
        assert_eq!(
            CivicPolicy::decode(&frame.encode(), &wrong),
            Err(CivicPolicyError::Binding)
        );
    }

    #[test]
    fn live_unpaid_nomination_stages_and_continues_exactly_in_detached_host() {
        let (mut j, mut live) = real_nomination();
        let exact = j.encode();
        let frame = CivicPolicy::capture(&live).unwrap().unwrap();
        let ticket = frame.pending.unwrap();
        let initial_worker = live
            .civilizations()
            .workers()
            .iter()
            .find(|w| w.id == ticket.worker)
            .unwrap();
        let original = (initial_worker.x, initial_worker.y);
        assert_ne!(original, HOME);
        let (mut cold_j, mut oracle) = Journal::reopen(&exact).unwrap();
        let bytes = frame.encode();
        let decoded = CivicPolicy::decode(&bytes, &oracle).unwrap();
        assert_eq!(frame, decoded);
        for (offset, value, error) in [
            (22, 0, CivicPolicyError::Shape),     // disabled with pending
            (28, 255, CivicPolicyError::Nominee), // unknown worker
            (32, 0, CivicPolicyError::Shape),     // time invalid
        ] {
            let mut corrupt = bytes.clone();
            corrupt[offset] = value;
            assert_eq!(CivicPolicy::decode(&corrupt, &oracle), Err(error));
        }
        assert_eq!(
            CivicPolicy::decode(&bytes[..bytes.len() - 1], &oracle),
            Err(CivicPolicyError::Shape)
        );
        // Only this fixture supplies an already verified truth/disjoint base.
        // Do not add an importer from the untrusted bytes into a live World.
        oracle.civic_expansion = decoded.enabled;
        oracle.civic_expansion_history = true;
        oracle.civic_rendezvous = decoded.pending;
        assert_eq!(
            oracle.canonical_bytes().unwrap(),
            live.canonical_bytes().unwrap()
        );
        let worked: std::collections::BTreeSet<_> = live
            .civilizations()
            .workers()
            .iter()
            .map(|a| (a.x, a.y))
            .collect();
        for (x, y) in worked {
            edit(&mut j, &mut live, x, y, Tool::Paint(EntropyMaterial::Stone));
            edit(
                &mut cold_j,
                &mut oracle,
                x,
                y,
                Tool::Paint(EntropyMaterial::Stone),
            );
        }
        j.advance(&mut live).unwrap();
        cold_j.advance(&mut oracle).unwrap();
        assert_eq!(
            oracle.canonical_bytes().unwrap(),
            live.canonical_bytes().unwrap()
        );
        let next = oracle
            .civilizations()
            .workers()
            .iter()
            .find(|w| w.id == ticket.worker)
            .unwrap();
        assert_eq!(
            (original.0.abs_diff(next.x) + original.1.abs_diff(next.y)),
            1
        );
        assert!(crate::staged_world_checkpoint::capture_staged_world(&oracle).is_err());
    }

    #[test]
    fn valid_policy_header_does_not_authorize_existing_paid_worker() {
        let (mut j, mut w, worker) = prepared();
        j.commit(&mut w, Command::SetCivicExpansion(true)).unwrap();
        let frame = CivicPolicy::capture(&w).unwrap().unwrap();
        j.commit(
            &mut w,
            Command::LaunchMigrant {
                source: 1,
                worker,
                x: SITE.0,
                y: SITE.1,
            },
        )
        .unwrap();
        assert!(w.migration_status().is_some());
        assert_eq!(CivicPolicy::capture(&w), Err(CivicPolicyError::PaidHistory));
        assert_eq!(
            CivicPolicy::decode(&frame.encode(), &w),
            Err(CivicPolicyError::PaidHistory)
        );
    }
}
