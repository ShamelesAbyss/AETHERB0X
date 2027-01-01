// SPDX-License-Identifier: Apache-2.0
//! Owner-only handoff for explicit private Frontier worlds.
use super::*;
use aetherbox::journal::rollover::{MAX_BASE_BYTES, MAX_TAIL_BYTES};
use std::ffi::c_void;

type CopyParts = unsafe extern "C" fn(*mut c_void, *const u8, usize, *const u8, usize) -> bool;

/// # Safety
/// Called on the exclusive host owner. The callback must copy the slices
/// during this call, never mutate or retain them, and never reenter the host.
/// A null base means the exact immutable generation is already on disk.
#[no_mangle]
pub unsafe extern "C" fn ab_android_rolling_capture(
    p: *mut Host,
    enroll: bool,
    previous: i64,
    ctx: *mut c_void,
    copy: Option<CopyParts>,
) -> bool {
    boundary(false, || {
        let Some(host) = (unsafe { own(p) }) else {
            return false;
        };
        let Some(copy) = copy else {
            return false;
        };
        let j = &host.journal;
        if enroll == j.is_rolling() || !host.world.is_frontier() || ctx.is_null() {
            return false;
        }
        // Staging must never convert the live portable world in place.
        let fresh;
        let journal = if enroll {
            let Ok(candidate) = j.new_rolling_copy(&host.world) else {
                return false;
            };
            fresh = candidate;
            &fresh
        } else {
            j
        };
        let Some((base, tail)) = journal.rolling_parts() else {
            return false;
        };
        let Some(generation) = tail
            .get(tail.len().saturating_sub(24)..)
            .and_then(|s| s.get(..8))
        else {
            return false;
        };
        let same = !enroll && previous > 0 && generation == previous.to_le_bytes();
        let (data, len) = if same {
            (ptr::null(), 0)
        } else {
            (base.as_ptr(), base.len())
        };
        unsafe { copy(ctx, data, len, tail.as_ptr(), tail.len()) }
    })
}

/// # Safety
/// Both arrays must be independently valid for their declared lengths, and
/// exact bytes must have passed this private slot's signed record verification.
/// Caller owns the returned handle and must destroy it on this same thread.
#[no_mangle]
pub unsafe extern "C" fn ab_android_reopen_rolling(
    base: *const u8,
    n: usize,
    tail: *const u8,
    m: usize,
) -> *mut Host {
    boundary(ptr::null_mut(), || {
        if base.is_null()
            || tail.is_null()
            || !(44..=MAX_BASE_BYTES).contains(&n)
            || !(52..=MAX_TAIL_BYTES).contains(&m)
        {
            return ptr::null_mut();
        }
        let base = unsafe { slice::from_raw_parts(base, n) };
        let tail = unsafe { slice::from_raw_parts(tail, m) };
        let Ok((journal, world)) =
            Journal::reopen_rolling_parts(base, tail, |a, b| a == base && b == tail)
        else {
            return ptr::null_mut();
        };
        if !journal.is_rolling() || !world.is_frontier() {
            return ptr::null_mut();
        }
        restored_host(journal, world)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Parts {
        base: Vec<u8>,
        tail: Vec<u8>,
    }

    unsafe extern "C" fn copy(
        ctx: *mut c_void,
        base: *const u8,
        n: usize,
        tail: *const u8,
        m: usize,
    ) -> bool {
        let parts = unsafe { &mut *ctx.cast::<Parts>() };
        if n > 0 {
            parts.base = unsafe { slice::from_raw_parts(base, n) }.to_vec();
        }
        parts.tail = unsafe { slice::from_raw_parts(tail, m) }.to_vec();
        true
    }
    fn capture(host: *mut Host, enroll: bool, generation: i64) -> Parts {
        let mut data = Parts::default();
        assert!(unsafe {
            ab_android_rolling_capture(
                host,
                enroll,
                generation,
                (&mut data as *mut Parts).cast(),
                Some(copy),
            )
        });
        data
    }
    fn open(base: &[u8], tail: &[u8]) -> *mut Host {
        unsafe { ab_android_reopen_rolling(base.as_ptr(), base.len(), tail.as_ptr(), tail.len()) }
    }
    #[test]
    fn explicit_copy_preserves_portable_source_and_continues_through_rollover() {
        unsafe {
            let original = ab_android_create_sized(9181, 0x709, false, 64);
            assert!(!original.is_null());
            let saved = own(original).unwrap().journal.encode();
            let first = capture(original, true, -1);
            assert!(first.base.starts_with(b"AFP1") && first.tail.starts_with(b"AFT1"));
            assert_eq!(saved, own(original).unwrap().journal.encode());
            let active = open(&first.base, &first.tail);
            assert!(!active.is_null());
            assert_eq!(ab_android_save(active, ptr::null_mut(), 0), 0);
            assert_eq!(ab_android_prepare_checkpoint(active), 0);
            for tick in 1..=40 {
                for p in [original, active] {
                    let host = own(p).unwrap();
                    host.journal.advance(&mut host.world).unwrap();
                }
                if !matches!(tick, 8 | 32 | 33 | 40) {
                    continue;
                }
                let next = capture(active, false, 1);
                let base = if tick <= 32 {
                    assert!(next.base.is_empty());
                    &first.base
                } else {
                    assert!(!next.base.is_empty());
                    assert!(open(&first.base, &next.tail).is_null());
                    &next.base
                };
                let restored = open(base, &next.tail);
                assert!(!restored.is_null());
                let control = own(original).unwrap().world.canonical_bytes().unwrap();
                assert!(own(restored).unwrap().world.canonical_bytes().unwrap() == control);
                assert_eq!(ab_android_save(restored, ptr::null_mut(), 0), 0);
                ab_android_destroy(restored);
            }
            ab_android_destroy(active);
            ab_android_destroy(original);
        }
    }
}
