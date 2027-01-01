//! Desktop-host C ABI qualification; this does not exercise a physical device.
use super::*;
use aetherbox::{
    hud::{Action, Category, Hud, HudHit},
    powers::Intensity,
    siltweave::{SiltweaveReceipt, SiltweaveSpec},
    Tool,
};

const PANE: [u16; 2] = [320, 440];

struct Session(*mut Host);

impl Session {
    fn open(bytes: &[u8]) -> Self {
        let host = unsafe { ab_android_reopen(bytes.as_ptr(), bytes.len()) };
        assert!(!host.is_null());
        Self(host)
    }

    fn action(&self, op: u32, point: [f32; 2], scalar: f32) -> i32 {
        unsafe {
            ab_android_action(
                self.0,
                PANE[0].into(),
                PANE[1].into(),
                op,
                point[0],
                point[1],
                scalar,
            )
        }
    }

    fn save(&self) -> Vec<u8> {
        unsafe {
            let n = ab_android_save(self.0, ptr::null_mut(), 0);
            assert!(n >= 32);
            let mut bytes = vec![0; n];
            assert_eq!(ab_android_save(self.0, bytes.as_mut_ptr(), n), n);
            bytes
        }
    }

    fn state(&mut self) -> Vec<u8> {
        unsafe { own(self.0).unwrap().world.canonical_bytes().unwrap() }
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        unsafe { ab_android_destroy(self.0) };
    }
}

fn find_control(probe: Hud, accept: impl Fn(Hud) -> bool) -> Option<([f32; 2], Hud)> {
    for y in (252..440u16).step_by(4) {
        for x in (4..320u16).step_by(4) {
            let mut trial = probe;
            let pos = [f32::from(x), f32::from(y)];
            if trial.tap(PANE, pos[0], pos[1]) == HudHit::Consumed && accept(trial) {
                return Some((pos, trial));
            }
        }
    }
    None
}

#[test]
fn real_siltweave_tap_and_abj7_reopen_match_native_journal() {
    let seed = 4507;
    let mut expected = World::new(seed, Preset::BoxWorld, 32).unwrap();
    let mut journal = Journal::new(seed, Preset::BoxWorld, 32).unwrap();
    for tool in [Tool::Raise, Tool::Rain] {
        assert_eq!(
            journal
                .commit(&mut expected, Command::Terrain { x: 2, y: 21, tool })
                .unwrap(),
            Receipt::Terrain
        );
    }
    journal.advance(&mut expected).unwrap();
    let legacy = journal.encode();
    let mut host = Session::open(&legacy);
    let (category_button, mut probe) =
        find_control(Hud::default(), |hud| hud.category() == Category::Weather)
            .expect("actual Weather category");
    assert_eq!(host.action(3, category_button, 1.), 1);
    let mut selected = false;
    for _ in 0..16 {
        if let Some((button, next)) = find_control(probe, |h| h.selected() == Action::Siltweave) {
            assert_eq!(host.action(3, button, 1.), 1);
            probe = next;
            selected = true;
            break;
        }
        let pager = [268., 364.];
        assert_eq!(probe.tap(PANE, pager[0], pager[1]), HudHit::Consumed);
        assert_eq!(host.action(3, pager, 1.), 1);
    }
    assert!(selected);
    // Close the drawer while retaining the selected Weather power.
    assert_eq!(
        probe.tap(PANE, category_button[0], category_button[1]),
        HudHit::Consumed
    );
    assert_eq!(probe.selected(), Action::Siltweave);
    assert_eq!(host.action(3, category_button, 1.), 1);
    assert_eq!(host.save(), legacy);
    let camera = Camera::fit(32, PANE);
    let tile = [35., 275.];
    assert_eq!(camera.hit(32, PANE, tile), Some([3, 21]));
    assert_eq!(probe.tap(PANE, tile[0], tile[1]), HudHit::Outside);

    assert_eq!(host.action(3, tile, 1.), 4, "accept native Siltweave");
    let spec = SiltweaveSpec {
        x: 3,
        y: 21,
        radius: 1,
        intensity: Intensity::Steady,
    };
    assert_eq!(
        journal
            .commit(&mut expected, Command::Siltweave(spec))
            .unwrap(),
        Receipt::SiltweaveSettled(SiltweaveReceipt {
            settled_mu: 2,
            source_tiles: 1,
            bank_tiles: 1
        })
    );
    let active = host.save();
    assert_eq!(&active[..4], b"ABJ7");
    assert_eq!(active, journal.encode());
    assert_eq!(host.state(), expected.canonical_bytes().unwrap());
    assert_eq!(unsafe { ab_android_prepare_checkpoint(host.0) }, 0);

    let mut cold = Session::open(&active);
    let mut invalid = active.clone();
    *invalid.last_mut().unwrap() ^= 1;
    assert!(unsafe { ab_android_reopen(invalid.as_ptr(), invalid.len()) }.is_null());
    assert_eq!(host.save(), active);
    assert_eq!(cold.save(), active);
    journal.advance(&mut expected).unwrap();
    assert_eq!(host.action(0, [0., 0.], 1.), 1);
    assert_eq!(cold.action(0, [0., 0.], 1.), 1);
    assert_eq!(cold.state(), expected.canonical_bytes().unwrap());
    assert_eq!(host.state(), cold.state());
    assert_eq!(host.save(), cold.save());
}

#[test]
fn fold_camera_keeps_specimen_under_pinch_without_painting() {
    use aetherbox::bestiary::Kind;
    use eidolith::entropy::EntropyMaterial;

    let (seed, side, preset) = (9181, 64, Preset::Continents);
    let mut world = World::new(seed, preset, side).unwrap();
    let mut journal = Journal::new(seed, preset, side).unwrap();
    let Receipt::Spawn(id) = journal
        .commit(
            &mut world,
            Command::Spawn {
                x: 22,
                y: 22,
                kind: Kind::AetherDrift,
            },
        )
        .unwrap()
    else {
        panic!("native specimen required");
    };
    let before = journal.encode();
    let state = world.canonical_bytes().unwrap();
    let mut host = Session::open(&before);
    assert_eq!(host.action(5, [0., 0.], 0.), 1, "pause without ticks");

    let mut collapsed = Hud::default();
    collapsed.set_dock_expanded(false);
    let (land, mut probe) = find_control(collapsed, |hud| {
        hud != collapsed && hud.category() == Category::Land
    })
    .expect("Land tab");
    assert_eq!(host.action(3, land, 1.), 1);
    let paint = (0..8)
        .find_map(|_| {
            if let Some((point, _)) = find_control(probe, |hud| {
                hud.selected() == Action::Paint(EntropyMaterial::Soil)
            }) {
                return Some(point);
            }
            let next = [268., 364.];
            assert_eq!(probe.tap(PANE, next[0], next[1]), HudHit::Consumed);
            assert_eq!(host.action(3, next, 1.), 1);
            None
        })
        .expect("soil brush");
    assert_eq!(host.action(3, paint, 1.), 1);
    assert_eq!(
        host.action(3, land, 1.),
        1,
        "collapse without clearing brush"
    );
    assert_eq!(host.action(4, [0., 0.], 1.), 1, "World → Fit whole map");

    let focus = [112.5, 172.5];
    let pick = |point| unsafe {
        let owner = own(host.0).unwrap();
        owner.camera(PANE).hit(side, PANE, point)
    };
    assert_eq!(pick(focus), Some([22, 22]));
    assert_eq!(pick([0.5, 60.5]), Some([0, 0]));
    assert_eq!(pick([319.5, 379.5]), Some([63, 63]));

    // Host action sequence: first pointer arms the stroke, second pointer
    // cancels it, then the recognizer supplies anchored scale samples.
    assert_eq!(host.action(6, focus, 1.), 0);
    assert!(unsafe { own(host.0).unwrap().paint_gesture.is_some() });
    assert_eq!(host.action(9, [0., 0.], 1.), 0);
    for _ in 0..8 {
        assert_eq!(host.action(2, focus, 2.), 1);
        assert_eq!(pick(focus), Some([22, 22]));
    }
    for point in [[focus[0] - 100., focus[1]], [focus[0] + 100., focus[1]]] {
        assert_eq!(pick(point), Some([22, 22]), "at least 200 px across a tile");
    }
    assert_eq!(host.action(8, focus, 1.), paint_gesture::DISCARDED);
    for _ in 0..8 {
        assert_eq!(host.action(2, focus, 0.5), 1);
        assert_eq!(pick(focus), Some([22, 22]), "keep the same specimen under the fingers");
    }
    assert_eq!(pick([10., 220.]), None, "minimum zoom includes map margin");
    // At 36% overview the board spans 115.2 px. Anchoring tile (22.5,22.5)
    // at (112.5,172.5) places its near edge at (72,132) and far edge at
    // (187.2,247.2). Verify both margins and both corner tiles.
    assert_eq!(pick([71., 131.]), None);
    assert_eq!(pick([73., 133.]), Some([0, 0]));
    assert_eq!(pick([186., 246.]), Some([63, 63]));
    assert_eq!(pick([188., 248.]), None);
    assert_eq!(host.save(), before);
    assert_eq!(host.state(), state);
    assert!(unsafe { own(host.0).unwrap().world.bestiary().get(id).is_some() });

    // Prove it was an armed, functional brush, not a disabled tool.
    assert_eq!(host.action(4, [0., 0.], 1.), 1);
    assert_eq!(host.action(6, focus, 1.), 0);
    assert_eq!(
        host.action(8, [focus[0] + 5., focus[1]], 1.),
        paint_gesture::COMMITTED
    );
    assert_ne!(host.save(), before);
}
