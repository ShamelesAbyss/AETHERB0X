//! Experimental global CAL1 replay, pinned to the current stock native boss
//! stack. It is not an ABJ save, rolling snapshot, or cross-platform float claim.
use crate::calamities::{Calamities, CalamityError, CalamityKind};
use eidolith::{
    entropy::{EntropyCell, EntropyMaterial},
    nexus::crc32_ieee,
};
use std::cell::{Cell, RefCell};

const MAX_BYTES: usize = 4 * 1024 * 1024;
const MAX_FRAMES: u32 = 4096;
const MAX_OBSERVATIONS: usize = 2048;
const HEADER: usize = 4 + 2 + 8 + 8 + 4;
const FOOTER: usize = 8 + 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TapeError {
    Invalid,
    Diverged,
    UnsupportedHistory,
}

pub struct CalamityTape {
    side: u16,
    ruleset: crate::Ruleset,
    tick: u64,
    baseline: u64,
    frames: u32,
    log: Vec<u8>,
    scene: Calamities,
    valid: bool,
}

type Observation = (u16, u16, Option<EntropyCell>);
#[derive(Default)]
struct Capture {
    queries: RefCell<Vec<Observation>>,
    overflow: Cell<bool>,
}

impl Capture {
    fn observe(
        &self,
        x: u16,
        y: u16,
        terrain: &impl Fn(u16, u16) -> Option<EntropyCell>,
    ) -> Option<EntropyCell> {
        let answer = terrain(x, y);
        let mut log = self.queries.borrow_mut();
        if log.len() == MAX_OBSERVATIONS {
            self.overflow.set(true);
        } else {
            log.push((x, y, answer));
        }
        answer
    }
    fn finish(self, frame: &mut Vec<u8>) -> bool {
        if self.overflow.get() {
            return false;
        }
        let queries = self.queries.into_inner();
        num(frame, (queries.len() as u16).to_le_bytes());
        for (x, y, answer) in queries {
            num(frame, x.to_le_bytes());
            num(frame, y.to_le_bytes());
            frame.push(u8::from(answer.is_some()));
            if let Some(c) = answer {
                frame.extend([c.material as u8, u8::from(c.burning)]);
                num(frame, c.elevation_cm.to_le_bytes());
                num(frame, c.water_mu.to_le_bytes());
                num(frame, c.lava_mu.to_le_bytes());
                num(frame, c.ice_mu.to_le_bytes());
            }
        }
        true
    }
}

impl CalamityTape {
    // V020's production owner runs directly. Never mistake a recorded
    // CAL1/CAL2 replay witness for a complete Frontier owner.
    pub(crate) fn freeze_frontier(&self, side: u16, tick: u64) -> Option<Vec<u8>> {
        if self.ruleset != crate::Ruleset::V020 || self.side != side || self.tick != tick
            || self.valid || self.frames != 0 || self.baseline != 0 || !self.log.is_empty()
        {
            return None;
        }
        self.scene.freeze_frontier(side, tick)
    }

    pub(crate) fn thaw_frontier(bytes: &[u8], side: u16, tick: u64) -> Option<Self> {
        let mut tape = Self::new_with_ruleset(side, crate::Ruleset::V020).ok()?;
        tape.tick = tick;
        tape.scene = Calamities::thaw_frontier(bytes, side, tick)?;
        Some(tape)
    }

    pub fn new(side: u16) -> Result<Self, TapeError> {
        Self::new_with_ruleset(side, crate::Ruleset::V010)
    }

    pub fn new_with_ruleset(side: u16, ruleset: crate::Ruleset) -> Result<Self, TapeError> {
        if !(16..=128).contains(&side) && side != 256 {
            return Err(TapeError::Invalid);
        }
        Ok(Self {
            side,
            ruleset,
            tick: 0,
            baseline: 0,
            frames: 0,
            log: Vec::new(),
            scene: Calamities::new_with_ruleset(side, ruleset),
            valid: ruleset == crate::Ruleset::V010,
        })
    }
    #[cfg(any(test, feature = "private-durable-preview"))]
    pub(crate) fn new_v020_proof(side: u16) -> Result<Self, TapeError> {
        let mut tape = Self::new_with_ruleset(side, crate::Ruleset::V020)?;
        tape.valid = true;
        Ok(tape)
    }

    pub fn scene(&self) -> &Calamities {
        &self.scene
    }
    pub fn tick(&self) -> u64 {
        self.tick
    }
    pub fn eligible(&self) -> bool {
        self.valid
    }
    fn push(&mut self, frame: Vec<u8>) {
        if self.frames == MAX_FRAMES || self.log.len() + frame.len() + HEADER + FOOTER > MAX_BYTES {
            self.invalidate();
        }
        if self.valid {
            self.frames += 1;
            self.log.extend(frame);
        }
    }
    fn invalidate(&mut self) {
        self.valid = false;
        self.log = Vec::new();
    }

    pub fn summon(
        &mut self,
        kind: CalamityKind,
        x: u16,
        y: u16,
        terrain: impl Fn(u16, u16) -> Option<EntropyCell>,
    ) -> Result<u32, CalamityError> {
        if !self.valid {
            return self.scene.summon(kind, x, y, terrain);
        }
        let cap = Capture::default();
        let id = self
            .scene
            .summon(kind, x, y, |x, y| cap.observe(x, y, &terrain))?;
        let mut f = vec![
            0,
            match kind {
                CalamityKind::Cindercoil => 0,
                CalamityKind::Flintskitter => 1,
            },
        ];
        num(&mut f, x.to_le_bytes());
        num(&mut f, y.to_le_bytes());
        num(&mut f, id.to_le_bytes());
        if cap.finish(&mut f) {
            self.push(f);
        } else {
            self.invalidate();
        }
        Ok(id)
    }
    pub fn drive(&mut self, id: u32, dx: i8, dy: i8) -> Result<(), CalamityError> {
        self.scene.drive(id, dx, dy)?;
        if self.valid {
            let mut f = vec![1, dx as u8, dy as u8];
            num(&mut f, id.to_le_bytes());
            self.push(f);
        }
        Ok(())
    }
    pub fn release(&mut self, id: u32) -> Result<(), CalamityError> {
        self.scene.release(id)?;
        if self.valid {
            let mut f = vec![2];
            num(&mut f, id.to_le_bytes());
            self.push(f);
        }
        Ok(())
    }
    pub fn burst(&mut self, id: u32, dx: i8, dy: i8) -> Result<u16, CalamityError> {
        let count = self.scene.burst(id, dx, dy)?;
        #[cfg(any(test, feature = "private-durable-preview"))]
        if self.valid && self.ruleset == crate::Ruleset::V020 {
            let mut f = vec![5, dx as u8, dy as u8];
            num(&mut f, id.to_le_bytes());
            num(&mut f, count.to_le_bytes());
            self.push(f);
            return Ok(count);
        }
        // CAL1 and the live V020 path must not omit a live emission.
        self.invalidate();
        Ok(count)
    }
    pub fn strike(&mut self, id: u32, x: u16, y: u16) -> Result<f32, CalamityError> {
        let hit = self.scene.strike(id, x, y)?;
        if self.valid {
            let mut f = vec![3];
            num(&mut f, id.to_le_bytes());
            num(&mut f, x.to_le_bytes());
            num(&mut f, y.to_le_bytes());
            num(&mut f, hit.to_bits().to_le_bytes());
            self.push(f);
        }
        Ok(hit)
    }
    pub fn step(&mut self, tick: u64, terrain: impl Fn(u16, u16) -> Option<EntropyCell>) {
        let _ = self.step_with_defenders(tick, terrain, &[]);
    }

    pub fn step_with_defenders(
        &mut self,
        tick: u64,
        terrain: impl Fn(u16, u16) -> Option<EntropyCell>,
        defenders: &[crate::calamities::DefenderTarget],
    ) -> Vec<crate::calamities::DefenderHit> {
        if tick <= self.tick {
            return Vec::new();
        }
        self.tick = tick;
        #[cfg(any(test, feature = "private-durable-preview"))]
        if self.ruleset == crate::Ruleset::V020 && !defenders.is_empty() {
            // CAL2 proof has no native defender input tape. Even a missed
            // target is unsupported; never reconstruct by removing inputs.
            self.invalidate();
        }
        if self.valid && self.frames == 0 {
            let hits = self.scene.step_with_defenders(tick, terrain, defenders);
            if !hits.is_empty() {
                self.invalidate();
            } else {
                self.baseline = tick;
            }
            return hits;
        }
        if !self.valid {
            return self.scene.step_with_defenders(tick, terrain, defenders);
        }
        let cap = Capture::default();
        let hits =
            self.scene
                .step_with_defenders(tick, |x, y| cap.observe(x, y, &terrain), defenders);
        let mut f = vec![4];
        num(&mut f, tick.to_le_bytes());
        if hits.is_empty() && cap.finish(&mut f) {
            self.push(f);
        } else {
            self.invalidate();
        }
        hits
    }

    pub fn best_defender_strike(
        &mut self,
        defenders: &[(u32, u16, u16, u16, u32)],
    ) -> Option<(u32, u16, u16, f32)> {
        let out = self.scene.best_defender_strike(defenders);
        if out.is_some() {
            self.invalidate();
        }
        out
    }

    pub fn defender_strike(
        &mut self,
        worker_x: u16,
        worker_y: u16,
        attack: u16,
        range: u32,
    ) -> Option<(u32, f32)> {
        let out = self
            .scene
            .defender_strike(worker_x, worker_y, attack, range);
        if out.is_some() {
            self.invalidate();
        }
        out
    }
    pub fn encode(&self) -> Result<Vec<u8>, TapeError> {
        if !self.valid || self.ruleset != crate::Ruleset::V010 {
            return Err(TapeError::UnsupportedHistory);
        }
        self.encode_body(b"CAL1")
    }

    #[cfg(any(test, feature = "private-durable-preview"))]
    pub(crate) fn encode_v020_proof(&self) -> Result<Vec<u8>, TapeError> {
        if !self.valid || self.ruleset != crate::Ruleset::V020 {
            return Err(TapeError::UnsupportedHistory);
        }
        self.encode_body(b"CAL2")
    }

    fn encode_body(&self, magic: &[u8; 4]) -> Result<Vec<u8>, TapeError> {
        let mut bytes = magic.to_vec();
        num(&mut bytes, self.side.to_le_bytes());
        num(&mut bytes, self.baseline.to_le_bytes());
        num(&mut bytes, self.tick.to_le_bytes());
        num(&mut bytes, self.frames.to_le_bytes());
        bytes.extend(&self.log);
        num(&mut bytes, self.scene.state_hash().to_le_bytes());
        let crc = crc32_ieee(&bytes);
        num(&mut bytes, crc.to_le_bytes());
        Ok(bytes)
    }

    pub fn decode(bytes: &[u8], side: u16, tick: u64) -> Result<Self, TapeError> {
        Self::decode_body(bytes, side, tick, b"CAL1", || Self::new(side))
    }

    #[cfg(any(test, feature = "private-durable-preview"))]
    pub(crate) fn decode_v020_proof(bytes: &[u8], side: u16, tick: u64) -> Result<Self, TapeError> {
        Self::decode_body(bytes, side, tick, b"CAL2", || Self::new_v020_proof(side))
    }

    fn decode_body(
        bytes: &[u8],
        side: u16,
        tick: u64,
        magic: &[u8; 4],
        make: impl FnOnce() -> Result<Self, TapeError>,
    ) -> Result<Self, TapeError> {
        if !(HEADER + FOOTER..=MAX_BYTES).contains(&bytes.len()) {
            return Err(TapeError::Invalid);
        }
        let (body, crc) = bytes.split_at(bytes.len() - 4);
        if crc32_ieee(body).to_le_bytes() != crc {
            return Err(TapeError::Invalid);
        }
        let mut r = Reader(body);
        if r.take(4)? != magic || r.u16()? != side {
            return Err(TapeError::Invalid);
        }
        let baseline = r.u64()?;
        if r.u64()? != tick || baseline > tick {
            return Err(TapeError::Invalid);
        }
        let frame_count = r.u32()?;
        if frame_count > MAX_FRAMES {
            return Err(TapeError::UnsupportedHistory);
        }
        let mut tape = make()?;
        tape.step(baseline, |_, _| None);
        let orig = r.0;
        for index in 0..frame_count {
            let tag = r.u8()?;
            if index == 0 && tag != 0 {
                return Err(TapeError::Invalid);
            }
            match tag {
                0 => {
                    let kind = match r.u8()? {
                        0 => CalamityKind::Cindercoil,
                        1 => CalamityKind::Flintskitter,
                        _ => return Err(TapeError::Invalid),
                    };
                    let (x, y, id) = (r.u16()?, r.u16()?, r.u32()?);
                    let q = r.queries(side)?;
                    let res = tape.scene.summon(kind, x, y, |x, y| q.answer(x, y));
                    q.finish()?;
                    if res != Ok(id) {
                        return Err(TapeError::Diverged);
                    }
                }
                1 => {
                    let (dx, dy, id) = (r.u8()? as i8, r.u8()? as i8, r.u32()?);
                    tape.scene
                        .drive(id, dx, dy)
                        .map_err(|_| TapeError::Diverged)?;
                }
                2 => tape
                    .scene
                    .release(r.u32()?)
                    .map_err(|_| TapeError::Diverged)?,
                3 => {
                    let (id, x, y, hit) = (r.u32()?, r.u16()?, r.u16()?, r.u32()?);
                    let res = tape
                        .scene
                        .strike(id, x, y)
                        .map_err(|_| TapeError::Diverged)?;
                    if res.to_bits() != hit {
                        return Err(TapeError::Diverged);
                    }
                }
                4 => {
                    let t = r.u64()?;
                    if t <= tape.tick || t > tick {
                        return Err(TapeError::Invalid);
                    }
                    let q = r.queries(side)?;
                    tape.scene.step(t, |x, y| q.answer(x, y));
                    q.finish()?;
                    tape.tick = t;
                }
                #[cfg(any(test, feature = "private-durable-preview"))]
                5 if tape.ruleset == crate::Ruleset::V020 => {
                    let (dx, dy, id, expected) = (r.u8()? as i8, r.u8()? as i8, r.u32()?, r.u16()?);
                    if tape.scene.burst(id, dx, dy) != Ok(expected) {
                        return Err(TapeError::Diverged);
                    }
                }
                _ => return Err(TapeError::Invalid),
            }
        }
        let end = orig
            .len()
            .checked_sub(r.0.len())
            .ok_or(TapeError::Invalid)?;
        let state = r.u64()?;
        if !r.0.is_empty() || tape.tick != tick {
            return Err(TapeError::Invalid);
        }
        if state != tape.scene.state_hash() {
            return Err(TapeError::Diverged);
        }
        tape.frames = frame_count;
        tape.log = orig[..end].to_vec();
        Ok(tape)
    }
}

fn num<const N: usize>(dst: &mut Vec<u8>, b: [u8; N]) {
    dst.extend(b);
}

struct Reader<'a>(&'a [u8]);
impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], TapeError> {
        let h = self.0.get(..n).ok_or(TapeError::Invalid)?;
        self.0 = &self.0[n..];
        Ok(h)
    }
    fn n<const N: usize>(&mut self) -> Result<[u8; N], TapeError> {
        self.take(N)?.try_into().map_err(|_| TapeError::Invalid)
    }
    fn u8(&mut self) -> Result<u8, TapeError> {
        Ok(self.n::<1>()?[0])
    }
    fn u16(&mut self) -> Result<u16, TapeError> {
        Ok(u16::from_le_bytes(self.n()?))
    }
    fn u32(&mut self) -> Result<u32, TapeError> {
        Ok(u32::from_le_bytes(self.n()?))
    }
    fn u64(&mut self) -> Result<u64, TapeError> {
        Ok(u64::from_le_bytes(self.n()?))
    }
    fn boolean(&mut self) -> Result<bool, TapeError> {
        match self.u8()? {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err(TapeError::Invalid),
        }
    }
    fn queries(&mut self, side: u16) -> Result<Answers, TapeError> {
        let n = self.u16()? as usize;
        if n > MAX_OBSERVATIONS {
            return Err(TapeError::UnsupportedHistory);
        }
        let mut list = Vec::with_capacity(n);
        for _ in 0..n {
            let (x, y) = (self.u16()?, self.u16()?);
            if x >= side || y >= side {
                return Err(TapeError::Invalid);
            }
            // These are all fields actually consumed by current Calamities'
            // RealmTerrain, summon and ground checks. Defaults below are
            // unobserved fields, NOT claims about world soil or other state.
            let mut answer = None;
            if self.boolean()? {
                answer = Some(EntropyCell {
                    material: EntropyMaterial::from_u8(self.u8()?).ok_or(TapeError::Invalid)?,
                    burning: self.boolean()?,
                    elevation_cm: i32::from_le_bytes(self.n()?),
                    water_mu: self.u32()?,
                    lava_mu: self.u32()?,
                    ice_mu: self.u32()?,
                    ..Default::default()
                });
            }
            list.push((x, y, answer));
        }
        Ok(Answers {
            list,
            pos: Cell::new(0),
            mismatch: Cell::new(false),
        })
    }
}
struct Answers {
    list: Vec<Observation>,
    pos: Cell<usize>,
    mismatch: Cell<bool>,
}
impl Answers {
    fn answer(&self, x: u16, y: u16) -> Option<EntropyCell> {
        let i = self.pos.get();
        if let Some(&(a, b, v)) = self.list.get(i) {
            self.pos.set(i + 1);
            if (a, b) == (x, y) {
                return v;
            }
        }
        // Conservative sentinel ONLY in staged local replay; flagged frame
        // can never be published even if the native call succeeds.
        self.mismatch.set(true);
        None
    }
    fn finish(&self) -> Result<(), TapeError> {
        if self.mismatch.get() || self.pos.get() != self.list.len() {
            return Err(TapeError::Diverged);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calamities::{DriveResult, ReceiptKind};
    use eidolith::projectiles::ProjectileKind;

    fn terrain(x: u16, y: u16) -> Option<EntropyCell> {
        (x < 48 && y < 48).then_some(EntropyCell {
            material: EntropyMaterial::Soil,
            ..Default::default()
        })
    }
    fn flood(x: u16, y: u16) -> Option<EntropyCell> {
        terrain(x, y).map(|mut c| {
            if (x, y) == (25, 25) {
                c.water_mu = 480;
            }
            c
        })
    }
    fn edit_crc(b: &mut [u8]) {
        let len = b.len() - 4;
        let crc = crc32_ieee(&b[..len]);
        b[len..].copy_from_slice(&crc.to_le_bytes());
    }

    #[test]
    fn v020_real_aimed_burst_resumes_native_cooldown_and_control_above_4096() {
        const BASE: u64 = 4096;
        let mut live = CalamityTape::new_v020_proof(48).unwrap();
        live.step(BASE, terrain);
        assert_eq!(live.frames, 0);
        let actor = live
            .summon(CalamityKind::Flintskitter, 24, 25, terrain)
            .unwrap();
        live.drive(actor, 1, 0).unwrap();
        let burst_at = HEADER + live.log.len();
        assert_eq!(live.burst(actor, 1, 0), Ok(3));
        assert_eq!(live.burst(actor, 1, 0), Err(CalamityError::Cooldown));
        assert_eq!(live.scene().encounters()[0].last_burst(), Some(BASE));
        assert_eq!(live.scene().projectiles().len(), 3);
        live.step(BASE + 1, terrain);
        let bytes = live.encode_v020_proof().unwrap();
        assert_eq!(&bytes[..4], b"CAL2");
        assert_eq!(live.encode(), Err(TapeError::UnsupportedHistory));
        assert!(CalamityTape::decode(&bytes, 48, BASE + 1).is_err());
        assert!(CalamityTape::decode_v020_proof(&bytes, 48, BASE).is_err());
        let mut forged = bytes.clone();
        forged[burst_at + 7] ^= 1; // wrong recorded shot count, not a CRC failure
        edit_crc(&mut forged);
        assert!(matches!(
            CalamityTape::decode_v020_proof(&forged, 48, BASE + 1),
            Err(TapeError::Diverged)
        ));

        let mut cold = CalamityTape::decode_v020_proof(&bytes, 48, BASE + 1).unwrap();
        assert_eq!(cold.encode_v020_proof().unwrap(), bytes);
        for tape in [&mut live, &mut cold] {
            assert_eq!(tape.burst(actor, 1, 0), Err(CalamityError::Cooldown));
            tape.release(actor).unwrap();
            assert_eq!(tape.burst(actor, 1, 0), Err(CalamityError::NotDriveable));
        }
        for tick in BASE + 2..=BASE + 6 {
            live.step(tick, terrain);
            cold.step(tick, terrain);
            assert_eq!(
                live.encode_v020_proof().unwrap(),
                cold.encode_v020_proof().unwrap()
            );
            assert_eq!(live.scene().state_hash(), cold.scene().state_hash());
        }
        for tape in [&mut live, &mut cold] {
            tape.drive(actor, 0, 1).unwrap();
            assert_eq!(tape.burst(actor, 0, 1), Ok(3));
            assert_eq!(tape.scene().encounters()[0].last_burst(), Some(BASE + 6));
            tape.release(actor).unwrap();
        }
        let final_bytes = live.encode_v020_proof().unwrap();
        assert_eq!(cold.encode_v020_proof().unwrap(), final_bytes);
        assert_eq!(
            CalamityTape::decode_v020_proof(&final_bytes, 48, BASE + 6)
                .unwrap()
                .encode_v020_proof()
                .unwrap(),
            final_bytes
        );
        let _ = cold.step_with_defenders(
            BASE + 7,
            terrain,
            &[crate::calamities::DefenderTarget {
                worker_id: 41,
                town: 1,
                x: 2.5,
                y: 2.5,
                radius: 0.42,
            }],
        );
        assert_eq!(cold.encode_v020_proof(), Err(TapeError::UnsupportedHistory));
    }

    #[test]
    fn stock_square_calamity_preserves_far_native_anchor_and_replay() {
        use eidolith::entropy::{EdgePolicy, EntropyGeometry, EntropyWorld};
        for side in [129, 255, 257] {
            assert!(matches!(CalamityTape::new(side), Err(TapeError::Invalid)));
        }
        let mut world = EntropyWorld::new(
            256,
            256,
            EntropyGeometry::TopDownPlanar,
            EdgePolicy::ClosedReflective,
            64,
        )
        .unwrap();
        let ground = EntropyCell {
            material: EntropyMaterial::Soil,
            ..Default::default()
        };
        for y in 232..=255 {
            for x in 232..=255 {
                world.set_cell(x, y, ground).unwrap();
            }
        }
        let terrain = |x, y| world.get_cell(i32::from(x), i32::from(y));
        let mut warm = CalamityTape::new(256).unwrap();
        assert_eq!(
            warm.summon(CalamityKind::Flintskitter, 255, 255, terrain),
            Err(CalamityError::Bounds)
        );
        let actor = warm
            .summon(CalamityKind::Flintskitter, 242, 242, terrain)
            .unwrap();
        warm.drive(actor, 1, 0).unwrap();
        for tick in 1..=6 {
            warm.step(tick, terrain);
        }
        assert_eq!(
            warm.scene().encounters()[0].drive_result(),
            Some(DriveResult::Advanced)
        );
        let bytes = warm.encode().unwrap();
        assert!(CalamityTape::decode(&bytes, 128, 6).is_err());
        let mut cold = CalamityTape::decode(&bytes, 256, 6).unwrap();
        assert_eq!(cold.encode().unwrap(), bytes);
        for tick in 7..=9 {
            warm.step(tick, terrain);
            cold.step(tick, terrain);
            assert_eq!(warm.encode().unwrap(), cold.encode().unwrap());
        }
    }

    #[test]
    fn real_steering_ward_and_native_patterns_continue_identically_after_cold_replay() {
        let mut live = CalamityTape::new(48).unwrap();
        live.step(1000, terrain);
        let actor = live
            .summon(CalamityKind::Flintskitter, 24, 25, terrain)
            .unwrap();
        let flyer = live
            .summon(CalamityKind::Cindercoil, 30, 24, terrain)
            .unwrap();
        assert!(live.strike(flyer, 30, 24).unwrap() > 0.0);
        live.drive(actor, 1, 0).unwrap();
        for t in 1001..=1008 {
            live.step(t, flood);
        }
        assert_eq!(
            live.scene().encounters()[0].drive_result(),
            Some(DriveResult::Blocked)
        );
        for t in 1009..=1014 {
            live.step(t, terrain);
        }
        assert_eq!(
            live.scene().encounters()[0].drive_result(),
            Some(DriveResult::Advanced)
        );
        live.release(actor).unwrap();
        let mut saw_native_fire = false;
        for t in 1015..=1160 {
            live.step(t, terrain);
            saw_native_fire |= live
                .scene()
                .projectiles()
                .iter()
                .any(|p| p.kind == ProjectileKind::Fireball);
        }
        assert!(saw_native_fire);
        let bytes = live.encode().unwrap();
        let mut cold = CalamityTape::decode(&bytes, 48, 1160).unwrap();
        assert_eq!(cold.encode().unwrap(), bytes);
        assert_eq!(cold.scene().state_hash(), live.scene().state_hash());
        assert!(cold
            .scene()
            .receipts()
            .any(|r| matches!(r.kind, ReceiptKind::Ward { .. })));
        for t in 1161..=1360 {
            for s in [&mut live, &mut cold] {
                s.step(t, terrain);
            }
            assert_eq!(cold.scene().state_hash(), live.scene().state_hash());
            assert_eq!(cold.scene().projectiles(), live.scene().projectiles());
            assert_eq!(
                cold.scene().terrain_reactions(),
                live.scene().terrain_reactions()
            );
            assert!(cold.scene().receipts().eq(live.scene().receipts()));
        }
        assert_eq!(cold.encode().unwrap(), live.encode().unwrap());
    }

    #[test]
    fn exact_order_extra_observations_and_partial_frames_fail_closed() {
        let mut s = CalamityTape::new(48).unwrap();
        s.summon(CalamityKind::Flintskitter, 24, 25, terrain)
            .unwrap();
        s.step(1, terrain);
        let bytes = s.encode().unwrap();
        assert!(CalamityTape::decode(&bytes, 47, 1).is_err());
        assert!(CalamityTape::decode(&bytes, 48, 2).is_err());
        for n in 0..bytes.len() {
            assert!(CalamityTape::decode(&bytes[..n], 48, 1).is_err());
        }
        let mut wrong = bytes.clone();
        let first_answer = HEADER + 12;
        wrong[first_answer] ^= 1;
        edit_crc(&mut wrong);
        assert!(matches!(
            CalamityTape::decode(&wrong, 48, 1),
            Err(TapeError::Diverged)
        ));
        let mut extra = bytes;
        let answer = extra[first_answer..first_answer + 23].to_vec();
        extra[HEADER + 10] = 3;
        extra.splice(first_answer..first_answer, answer);
        edit_crc(&mut extra);
        assert!(matches!(
            CalamityTape::decode(&extra, 48, 1),
            Err(TapeError::Diverged)
        ));
    }

    #[test]
    fn overflow_refuses_checkpoint_but_does_not_pause_native_play() {
        let mut s = CalamityTape::new(48).unwrap();
        let id = s
            .summon(CalamityKind::Flintskitter, 24, 25, terrain)
            .unwrap();
        for _ in 0..MAX_FRAMES {
            s.drive(id, 0, 0).unwrap();
        }
        assert!(!s.eligible());
        assert_eq!(s.encode(), Err(TapeError::UnsupportedHistory));
        s.step(9, terrain);
        assert_eq!(s.tick(), 9);
        assert_eq!(
            s.scene().encounters()[0].drive_result(),
            Some(DriveResult::Held)
        );
    }
}
