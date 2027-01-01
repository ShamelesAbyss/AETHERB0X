// SPDX-License-Identifier: Apache-2.0
//! Native Android host checks. No Keystore, UI, or device timing claims.
use super::*;
use std::time::Instant;

struct Owner(*mut Host);

impl Owner {
    fn new(p: *mut Host) -> Self {
        assert!(!p.is_null(), "host rejected");
        Self(p)
    }

    fn state(&mut self) -> Vec<u8> {
        unsafe { own(self.0).unwrap().world.canonical_bytes().unwrap() }
    }

    fn save(&mut self) -> Vec<u8> {
        unsafe {
            let n = ab_android_save(self.0, ptr::null_mut(), 0);
            let mut journal = vec![0; n];
            assert_eq!(ab_android_save(self.0, journal.as_mut_ptr(), n), n);
            assert!(journal.starts_with(b"ABJF"));
            journal
        }
    }

    fn advance(&mut self, ticks: usize) {
        let host = unsafe { own(self.0).unwrap() };
        for _ in 0..ticks {
            host.journal.advance(&mut host.world).unwrap();
        }
    }

    fn capture(&mut self) -> Vec<u8> {
        unsafe {
            let n = ab_android_prepare_checkpoint(self.0);
            assert!((12..=MAX_AFP1).contains(&n), "bad AFP1 length {n}");
            let mut payload = vec![0; n];
            assert_eq!(
                ab_android_take_checkpoint(self.0, payload.as_mut_ptr(), n - 1),
                0
            );
            assert_eq!(
                ab_android_take_checkpoint(self.0, payload.as_mut_ptr(), n),
                n
            );
            assert_eq!(
                ab_android_take_checkpoint(self.0, payload.as_mut_ptr(), n),
                0
            );
            assert!(payload.starts_with(b"AFP1"));
            payload
        }
    }
}

impl Drop for Owner {
    fn drop(&mut self) {
        unsafe { ab_android_destroy(self.0) };
    }
}

fn local(journal: &[u8], payload: &[u8]) -> *mut Host {
    unsafe {
        ab_android_reopen_local(
            journal.as_ptr(),
            journal.len(),
            payload.as_ptr(),
            payload.len(),
        )
    }
}

fn compare(mut source: Owner, journal: &[u8]) {
    assert_eq!(source.save(), journal);
    let before = source.state();
    let atlas = Rc::downgrade(&unsafe { own(source.0).unwrap() }.atlas);
    let start = Instant::now();
    let mut body = source.capture();
    let capture = start.elapsed();
    let start = Instant::now();
    let mut cached = Owner::new(local(journal, &body));
    let restore = start.elapsed();
    println!(
        "Android host ABI tick={} journal={} AFP1={} capture={capture:?} shared_atlas={restore:?}",
        unsafe { ab_android_tick(source.0) },
        journal.len(),
        body.len()
    );
    assert_eq!(cached.save(), journal);
    assert!(cached.state() == before);
    assert!(atlas.ptr_eq(&Rc::downgrade(&unsafe { own(cached.0).unwrap() }.atlas)));
    body[1] = b'C';
    assert!(local(journal, &body).is_null());
    body[1] = b'F';
    let mut legacy = journal.to_vec();
    legacy[3] = b'1';
    assert!(local(&legacy, &body).is_null());
    assert!(local(journal, &body[..11]).is_null());
    assert_eq!(source.save(), journal);
    source.advance(4);
    cached.advance(4);
    let after = source.state();
    assert!(cached.state() == after);
    assert_eq!(cached.save(), source.save());
    assert!(
        local(&source.save(), &body).is_null(),
        "stale checkpoint accepted"
    );
    drop(source);
    drop(cached);
    assert!(atlas.upgrade().is_none(), "last owner retained pixels");
    let start = Instant::now();
    let mut cold = Owner::new(local(journal, &body));
    println!("Android host ABI cold_atlas={:?}", start.elapsed());
    assert_eq!(cold.save(), journal);
    assert!(cold.state() == before);
    cold.advance(4);
    assert!(cold.state() == after);
}

#[test]
fn frontier_checkpoint_cold_and_continued() {
    for selector in [0x709, 0xf09] {
        let mut host = Owner::new(ab_android_create_sized(9181, selector, false, 64));
        host.advance(8);
        let journal = host.save();
        let mut replay = Owner::new(unsafe { ab_android_reopen(journal.as_ptr(), journal.len()) });
        assert!(host.state() == replay.state());
        drop(replay);
        compare(host, &journal);
    }
}

#[test]
fn atlas_reuse_never_crosses_seeds() {
    let a = board_atlas(9181).unwrap();
    let b = board_atlas(4507).unwrap();
    assert!(!Rc::ptr_eq(&a, &b));
    assert!(Rc::ptr_eq(&a, &board_atlas(9181).unwrap()));
    let weak = Rc::downgrade(&b);
    drop(b);
    assert!(weak.upgrade().is_none());
}

#[test]
#[ignore = "supply an existing portable ABJF demo via AETHERBOX_FRONTIER_DEMO"]
fn imported_frontier_checkpoint_benchmark() {
    let bytes = std::fs::read(std::env::var_os("AETHERBOX_FRONTIER_DEMO").unwrap()).unwrap();
    assert!(bytes.starts_with(b"ABJF"));
    let start = Instant::now();
    let replay = Owner::new(unsafe { ab_android_reopen(bytes.as_ptr(), bytes.len()) });
    println!("Android host ABI full replay={:?}", start.elapsed());
    compare(replay, &bytes);
}
