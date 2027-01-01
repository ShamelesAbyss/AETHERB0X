//! Watershed settlements seed their own fields. The ordinary plot ledger
//! charges two food; only a live forager on a mature plot can deliver a crop.
//! No extra economy, random state or invisible population lives here.
use crate::{crop_lease, crop_plots::CropPlot, World};
use eidolith::entropy::EntropyMaterial;

impl World {
    /// Only the new preset gets automatic seed purchases. Old ABJ worlds
    /// retain player-directed crops and exactly the original command timing.
    pub(crate) fn sow_valley_fields(&mut self, tick: u64) {
        if (self.preset != crate::Preset::Watershed && !self.preset.is_forged()) || tick % 4 != 0 {
            return;
        }
        for i in 0..self.civilizations.towns().len() {
            let t = self.civilizations.towns()[i];
            let people = u16::from(t.residents);
            // Keep one meal in reserve, and let a well-supplied town forage,
            // trade and build. Avoid commandeering a player-assigned field.
            if people == 0
                || t.food < people + 2
                || t.food > 8 * people + 16
                || self.farmhand(t.id).is_some()
                || self.civic_rendezvous.is_some_and(|r| r.source == t.id)
                || !self
                    .civilizations
                    .workers()
                    .iter()
                    .any(|w| w.town == t.id && w.hp > 0 && !self.civilizations.worker_away(w.id))
            {
                continue;
            }
            let plots = self.crops().map_or(&[][..], |a| a.plots());
            // Keep room for the player's paid fields. An unattended field
            // may remain if its assigned worker was lost or left by boat.
            if plots.iter().any(|p| p.town() == t.id) {
                continue;
            }
            let mut best = None;
            for dy in -2i16..=2 {
                for dx in -2i16..=2 {
                    let distance = dx.unsigned_abs() + dy.unsigned_abs();
                    if !(1..=2).contains(&distance) {
                        continue;
                    }
                    let (Some(x), Some(y)) =
                        (t.x.checked_add_signed(dx), t.y.checked_add_signed(dy))
                    else {
                        continue;
                    };
                    let Some(c) = self.cell(x, y) else { continue };
                    if c.material != EntropyMaterial::Soil
                        || c.water_mu >= 32
                        || c.burning
                        || c.lava_mu > 0
                        || c.ice_mu > 0
                        || c.soil_moisture_mu < 120
                        || !(30..=410).contains(&c.temp_d10)
                        || c.influence_fields[3] > 200
                        || !crop_lease(&self.civilizations, t.id, (x, y))
                        || plots.iter().map(CropPlot::tile).any(|p| p == (x, y))
                    {
                        continue;
                    }
                    let fast = c.soil_moisture_mu >= 260 && (120..=320).contains(&c.temp_d10);
                    // Prefer a short walk and fertile ground, then the wetter site.
                    let score = (!fast, distance, std::cmp::Reverse(c.soil_moisture_mu), x, y);
                    if best.map_or(true, |old| score < old) {
                        best = Some(score);
                    }
                }
            }
            let Some((_, _, _, x, y)) = best else {
                continue;
            };
            if let Ok(plot) = self.plant_crop(t.id, x, y) {
                // This is just an order. Existing walking, custody, damage,
                // maturation, lease checks and harvest rules still apply.
                let _ = self.assign_farmhand(plot);
            }
        }
    }
}
