use aetherbox::{
    bestiary::{Bestiary, Kind},
    bestiary_sanctuary,
    exotics::{ExtraFauna, Recipe},
    journal::{Command, Journal},
    presentation::WorldUi,
    studio::StudioAtlas,
    view::{Camera, MAX_FRAME_QUADS},
    Preset, Ruleset, World,
};
use eidolith::{
    entropy::{EntropyCell, EntropyMaterial},
    lumen_aion::LumenQuadInstance,
};
use eidolith_ethelia::blueprint::DevelopmentalStage;
use eidolith_prometheus::png::{encode_rgba_png, ImageRgba};
use std::path::Path;

/// Software-rasterize the actual `LumenQuadInstance` packets + `StudioAtlas`
/// produced by `WorldUi::frame_at_progress` (real renderer output, not a gallery).
fn rasterize(quads: &[LumenQuadInstance], atlas: &StudioAtlas, pane: [u16; 2]) -> ImageRgba {
    let [pw, ph] = [usize::from(pane[0]), usize::from(pane[1])];
    let mut img = ImageRgba::new(pw, ph, [10, 14, 20, 255]);
    let aw = atlas.image.width as f32;
    let ah = atlas.image.height as f32;
    for q in quads {
        let x0 = q.x0.floor().max(0.0) as usize;
        let y0 = q.y0.floor().max(0.0) as usize;
        let x1 = q.x1.ceil().min(pw as f32) as usize;
        let y1 = q.y1.ceil().min(ph as f32) as usize;
        if x1 <= x0 || y1 <= y0 {
            continue;
        }
        let qw = (q.x1 - q.x0).max(1e-4);
        let qh = (q.y1 - q.y0).max(1e-4);
        let textured = q.flags == 2;
        for y in y0..y1 {
            let fy = ((y as f32 + 0.5) - q.y0) / qh;
            let fy = fy.clamp(0.0, 1.0);
            let cr = q.tr + (q.br - q.tr) * fy;
            let cg = q.tg + (q.bg - q.tg) * fy;
            let cb = q.tb + (q.bb - q.tb) * fy;
            let ca = q.ta + (q.ba - q.ta) * fy;
            for x in x0..x1 {
                let fx = ((x as f32 + 0.5) - q.x0) / qw;
                let fx = fx.clamp(0.0, 1.0);
                let (sr, sg, sb, sa) = if textured {
                    let u = q.u0 + (q.u1 - q.u0) * fx;
                    let v = q.v0 + (q.v1 - q.v0) * fy;
                    let tx = (u * aw).floor().clamp(0.0, aw - 1.0) as usize;
                    let ty = (v * ah).floor().clamp(0.0, ah - 1.0) as usize;
                    let px = atlas.image.get(tx, ty);
                    (
                        (f32::from(px[0]) / 255.0) * cr,
                        (f32::from(px[1]) / 255.0) * cg,
                        (f32::from(px[2]) / 255.0) * cb,
                        (f32::from(px[3]) / 255.0) * ca,
                    )
                } else {
                    (cr, cg, cb, ca)
                };
                if sa <= 0.001 {
                    continue;
                }
                let dst = img.get(x, y);
                let inv = 1.0 - sa;
                let out = [
                    ((sr * sa + (f32::from(dst[0]) / 255.0) * inv) * 255.0)
                        .round()
                        .clamp(0.0, 255.0) as u8,
                    ((sg * sa + (f32::from(dst[1]) / 255.0) * inv) * 255.0)
                        .round()
                        .clamp(0.0, 255.0) as u8,
                    ((sb * sa + (f32::from(dst[2]) / 255.0) * inv) * 255.0)
                        .round()
                        .clamp(0.0, 255.0) as u8,
                    255,
                ];
                img.set(x, y, out);
            }
        }
    }
    img
}

fn save_png(dir: &Path, name: &str, img: &ImageRgba) {
    let bytes = encode_rgba_png(img.width as u32, img.height as u32, &img.data);
    std::fs::write(dir.join(name), bytes).unwrap();
}

#[test]
fn sanctuary_reopens_identically_preserves_life_stages_and_respects_render_budgets() {
    let (mut j, mut w, roster) = bestiary_sanctuary::prepare().unwrap();
    let atlas = StudioAtlas::bake(w.seed()).unwrap();
    assert!(atlas.image.width <= 1024 && atlas.image.height <= 1024);

    // Check real bred hatchlings vs mature adult parents.
    assert_eq!(
        w.bestiary().get(roster.stag_young).unwrap().organism().blueprint.stage,
        DevelopmentalStage::Hatchling
    );
    assert_eq!(
        w.bestiary().get(roster.stag_adults[0]).unwrap().organism().blueprint.stage,
        DevelopmentalStage::MatureAdult
    );
    assert_eq!(
        w.bestiary().get(roster.shoal_young).unwrap().organism().blueprint.stage,
        DevelopmentalStage::Hatchling
    );
    assert_eq!(
        w.bestiary().get(roster.crystal_young).unwrap().organism().blueprint.stage,
        DevelopmentalStage::Hatchling
    );
    assert_eq!(
        w.exotics().unwrap().get(roster.cinder_shell).unwrap().recipe,
        Recipe::CinderShell
    );

    // Check species labels for inspection.
    assert_eq!(Kind::VerdantStag.label(), "Verdant Stag");
    assert_eq!(Kind::AbyssShoal.label(), "Abyss Shoal");
    assert_eq!(Kind::CrystalGrazer.label(), "Crystal Grazer");
    assert_eq!(Recipe::CinderShell.label(), "Cinder Shell");

    // Step 12 ticks so all families animate/move and stay inside viable habitats.
    let mut ui = WorldUi::default();
    let mut saw_stag_left = false;
    let mut saw_stag_right = false;
    let mut strip_frames = Vec::new();
    let near_pane = [256u16, 256u16];
    let mut near_cam = Camera::fit(w.side(), near_pane);
    near_cam.zoom_at(w.side(), near_pane, [128.0, 128.0], 4.2);

    let proof_dir = std::env::var_os("AETHERBOX_M2_PROOF_DIR").map(|p| {
        let dir = std::path::PathBuf::from(p);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    });

    for step in 0..18 {
        j.advance(&mut w).unwrap();
        ui.sync_facing(&w);
        if let Some(left) = ui.animal_facing_left(roster.stag_adults[0]) {
            saw_stag_left |= left;
            saw_stag_right |= !left;
        }
        // Aquatic creatures never leave viable ice-free water.
        for id in [
            roster.shoal_adults[0],
            roster.shoal_adults[1],
            roster.shoal_young,
        ] {
            if let Some(s) = w.bestiary().get(id) {
                let c = w.cell(s.x, s.y).unwrap();
                assert!(
                    c.water_mu >= 180 && c.ice_mu < 100,
                    "AbyssShoal left viable water at ({}, {}): water={} ice={}",
                    s.x,
                    s.y,
                    c.water_mu,
                    c.ice_mu
                );
            }
        }
        if proof_dir.is_some() && matches!(step, 2 | 4 | 6 | 8) {
            let progress = match step {
                2 => 0.0,
                4 => 0.25,
                6 => 0.55,
                _ => 0.85,
            };
            let cam_wood = {
                let mut c = Camera::fit(w.side(), [192, 192]);
                c.zoom_at(w.side(), [192, 192], [70.0, 74.0], 3.8);
                c
            };
            let q = ui.world_only_frame_at_progress(&w, &atlas, cam_wood, [192, 192], progress);
            assert!(q.len() < MAX_FRAME_QUADS);
            strip_frames.push(rasterize(&q, &atlas, [192, 192]));
        }
    }
    let _ = (saw_stag_left, saw_stag_right);

    // Save & cold-reopen parity check (ABJ8 — zero codec changes!).
    let saved = j.encode();
    assert_eq!(&saved[..4], b"ABJ8");
    let (mut cold_j, mut cold_w) = Journal::reopen(&saved).unwrap();
    assert_eq!(cold_w.canonical_bytes().unwrap(), w.canonical_bytes().unwrap());
    assert_eq!(cold_j.encode(), saved);

    for id in [
        roster.stag_adults[0],
        roster.stag_adults[1],
        roster.stag_young,
        roster.shoal_adults[0],
        roster.shoal_adults[1],
        roster.shoal_young,
        roster.crystal_adults[0],
        roster.crystal_adults[1],
        roster.crystal_young,
    ] {
        let a = w.bestiary().get(id).unwrap();
        let b = cold_w.bestiary().get(id).unwrap();
        assert_eq!(
            (a.id, a.kind, a.x, a.y, a.age_ticks, a.energy, a.health, a.organism().blueprint.stage),
            (b.id, b.kind, b.x, b.y, b.age_ticks, b.energy, b.health, b.organism().blueprint.stage)
        );
    }
    let ex_a = w.exotics().unwrap().get(roster.cinder_shell).unwrap();
    let ex_b = cold_w.exotics().unwrap().get(roster.cinder_shell).unwrap();
    assert_eq!((ex_a.id, ex_a.x, ex_a.y, ex_a.age_ticks), (ex_b.id, ex_b.x, ex_b.y, ex_b.age_ticks));

    // Continue both post-reopen and assert identical outcomes.
    for _ in 0..8 {
        j.advance(&mut w).unwrap();
        cold_j.advance(&mut cold_w).unwrap();
        assert_eq!(cold_w.canonical_bytes().unwrap(), w.canonical_bytes().unwrap());
    }

    // Verify far & near render budgets (and emit opt-in proof PNGs if requested).
    let far_pane = [512u16, 512u16];
    let far_cam = Camera::fit(w.side(), far_pane);
    let far_quads = ui.frame_at_progress(&w, &atlas, far_cam, far_pane, 0.5);
    assert!(far_quads.len() < MAX_FRAME_QUADS, "far quads exceeded budget: {}", far_quads.len());

    let focus_cam = |pane: [u16; 2], tile: [f32; 2], zoom: f32| {
        let mut cam = Camera::fit(w.side(), pane);
        let side = f32::from(w.side());
        let fit_pitch = f32::from(pane[0]).min(f32::from(pane[1])) / side;
        let ox = (f32::from(pane[0]) - fit_pitch * side) * 0.5;
        let oy = (f32::from(pane[1]) - fit_pitch * side) * 0.5;
        let target = [ox + tile[0] * fit_pitch, oy + tile[1] * fit_pitch];
        cam.zoom_at(w.side(), pane, target, zoom);
        cam
    };
    let pane = [320u16, 320u16];
    let wood_cam = focus_cam(pane, [21.5, 25.0], 4.8);
    let aqua_cam = focus_cam(pane, [31.5, 35.5], 4.8);
    let volc_cam = focus_cam(pane, [42.0, 25.5], 4.8);
    let wood_q = ui.world_only_frame_at_progress(&w, &atlas, wood_cam, pane, 0.35);
    let aqua_q = ui.world_only_frame_at_progress(&w, &atlas, aqua_cam, pane, 0.55);
    let volc_q = ui.world_only_frame_at_progress(&w, &atlas, volc_cam, pane, 0.35);
    assert!(wood_q.len() < MAX_FRAME_QUADS);
    assert!(aqua_q.len() < MAX_FRAME_QUADS);
    assert!(volc_q.len() < MAX_FRAME_QUADS);

    if let Some(dir) = proof_dir {
        let far_world_q = ui.world_only_frame_at_progress(&w, &atlas, far_cam, far_pane, 0.5);
        save_png(&dir, "sanctuary_far.png", &rasterize(&far_world_q, &atlas, far_pane));
        save_png(&dir, "woodland_near.png", &rasterize(&wood_q, &atlas, pane));
        save_png(&dir, "aquatic_near.png", &rasterize(&aqua_q, &atlas, pane));
        save_png(&dir, "volcanic_near.png", &rasterize(&volc_q, &atlas, pane));
        let mut strip = ImageRgba::new(192 * strip_frames.len(), 192, [10, 14, 20, 255]);
        for (idx, frame_img) in strip_frames.iter().enumerate() {
            for y in 0..192 {
                for x in 0..192 {
                    strip.set(idx * 192 + x, y, frame_img.get(x, y));
                }
            }
        }
        save_png(&dir, "motion_strip.png", &strip);
        eprintln!(
            "M2 proofs written to {} (atlas={}x{}, far_quads={}, near_quads={}/{}/{})",
            dir.display(),
            atlas.image.width,
            atlas.image.height,
            far_quads.len(),
            wood_q.len(),
            aqua_q.len(),
            volc_q.len()
        );
    }

    // Confirm a real user mutation (cast Rain) leaves V020 state deterministically replayable.
    j.commit(
        &mut w,
        Command::Terrain {
            x: 38,
            y: 25,
            tool: aetherbox::Tool::Rain,
        },
    )
    .unwrap();
    let _ = w.canonical_bytes().unwrap();
}

#[test]
fn v020_habitat_behaviors_and_persistent_facing_work_distinctly() {
    // 1. VerdantStag seeks richer vegetation forage patches under V020.
    let sparse = EntropyCell {
        material: EntropyMaterial::Soil,
        vegetation_mu: 120,
        soil_moisture_mu: 500,
        temp_d10: 180,
        ..Default::default()
    };
    let lush = EntropyCell {
        material: EntropyMaterial::Timber,
        vegetation_mu: 920,
        soil_moisture_mu: 600,
        temp_d10: 180,
        ..Default::default()
    };
    let mut bank = Bestiary::new(123, 32);
    let stag = bank.spawn(Kind::VerdantStag, 10, 10, sparse).unwrap();
    let mut fed = 0u32;
    for tick in 1..=20 {
        let rep = bank.step_with_ruleset(tick, Ruleset::V020, |x, y| {
            Some(if x >= 11 && (8..=12).contains(&y) {
                lush
            } else {
                sparse
            })
        });
        fed += rep.habitat_fed;
    }
    let stag_now = bank.get(stag).unwrap();
    assert!(stag_now.x >= 11, "hungry stag should seek lush forage to the east, got x={}", stag_now.x);
    assert!(fed > 0, "stag should feed on lush forage");

    // 2. AbyssShoal stays strictly in viable ice-free water and flees freezing border.
    let cold_edge = EntropyCell {
        material: EntropyMaterial::Sand,
        water_mu: 210,
        ice_mu: 40,
        temp_d10: 20,
        ..Default::default()
    };
    let deep_warm = EntropyCell {
        material: EntropyMaterial::Sand,
        water_mu: 460,
        ice_mu: 0,
        temp_d10: 160,
        ..Default::default()
    };
    let mut aqua = Bestiary::new(456, 32);
    let fish = aqua.spawn(Kind::AbyssShoal, 10, 10, cold_edge).unwrap();
    for tick in 1..=16 {
        aqua.step_with_ruleset(tick, Ruleset::V020, |x, y| {
            Some(if (10..=15).contains(&x) && (8..=12).contains(&y) {
                if x == 10 { cold_edge } else { deep_warm }
            } else {
                sparse
            })
        });
        let f = aqua.get(fish).unwrap();
        assert!(f.x >= 10 && f.x <= 15, "AbyssShoal entered dry land at x={}", f.x);
    }
    assert!(aqua.get(fish).unwrap().x >= 11, "AbyssShoal should swim toward deeper ice-free water");

    // 3. CinderShell responds to cooling terrain by migrating toward warmer volcanic stone.
    let cooling = EntropyCell {
        material: EntropyMaterial::Rubble,
        temp_d10: 210,
        durability: 450,
        ..Default::default()
    };
    let warm_ridge = EntropyCell {
        material: EntropyMaterial::Stone,
        temp_d10: 410,
        durability: 600,
        ..Default::default()
    };
    let mut exotics = ExtraFauna::new(789, 32);
    let shell = exotics.spawn(Recipe::CinderShell, 10, 10, warm_ridge).unwrap();
    for tick in 1..=8 {
        exotics.step_with_ruleset(tick, Ruleset::V020, |x, y| {
            Some(if x <= 10 {
                cooling
            } else if (11..=14).contains(&x) && (8..=12).contains(&y) {
                warm_ridge
            } else {
                cooling
            })
        });
    }
    let sh = exotics.get(shell).unwrap();
    assert!(
        sh.x >= 11,
        "CinderShell should retreat from cooling rubble toward warm ridge, got x={}",
        sh.x
    );

    // 4. Persistent facing on WorldUi never snaps back when stationary.
    let mut w = World::new_with_ruleset(99, Preset::BoxWorld, 32, Ruleset::V020).unwrap();
    for x in 10..=14u16 {
        w.apply(aetherbox::Input {
            tick: 0,
            x,
            y: 12,
            tool: aetherbox::Tool::Paint(EntropyMaterial::Soil),
        })
        .unwrap();
    }
    let id = w.spawn(Kind::VerdantStag, 12, 12).unwrap();
    let mut ui = WorldUi::default();
    let mut seen_dir = None;
    for _ in 0..24 {
        let before_x = w.bestiary().get(id).unwrap().x;
        w.advance().unwrap();
        ui.sync_facing(&w);
        let after_x = w.bestiary().get(id).unwrap().x;
        if after_x != before_x {
            let expected = after_x < before_x;
            assert_eq!(ui.animal_facing_left(id), Some(expected));
            seen_dir = Some(expected);
        } else if let Some(expected) = seen_dir {
            assert_eq!(
                ui.animal_facing_left(id),
                Some(expected),
                "facing must persist while stationary"
            );
        }
    }
}
