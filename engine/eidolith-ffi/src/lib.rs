//! Versioned C ABI for EIDOLITH v0.6.0 AION & backward-compatible legacy ABIs.
#![deny(unsafe_op_in_unsafe_fn)]

pub mod aion_v1;
#[cfg(feature = "legacy-subsystems")]
pub mod engine_v2;
#[cfg(feature = "horizon-v2")]
pub mod horizon_v2;
#[cfg(feature = "cosmogenesis-v4")]
pub mod cosmogenesis_v4;
#[cfg(feature = "legacy-subsystems")]
pub mod leviathan_v1;
#[cfg(feature = "legacy-subsystems")]
pub mod noosphere_v1;
#[cfg(feature = "legacy-subsystems")]
pub mod runtime_v2;
#[cfg(feature = "legacy-subsystems")]
pub mod worldforge_v1;

#[cfg(feature = "legacy-subsystems")]
mod frame_v1_impl {
    use eidolith::frame::{Frame, FrameBuilder, FrameError, Material, MAX_CELLS, PACKET_HEADER_LEN};
    use std::cell::RefCell;
    use std::panic::{catch_unwind, AssertUnwindSafe};
    use std::{ptr, slice};

    const BAD_BUFFER: i32 = -1;
    const BAD_PACKET: i32 = -2;
    const OUTPUT_TOO_SMALL: i32 = -3;
    const INTERNAL: i32 = -4;
    const EDF_HEADER: usize = 34;
    const MAX_EDL: usize = PACKET_HEADER_LEN + 2 * MAX_CELLS;
    const MAX_EDF: usize = EDF_HEADER + 3 * MAX_CELLS;

    #[derive(Default)]
    struct Scratch {
        builder: FrameBuilder,
        wire: Vec<u8>,
    }

    thread_local! {
        static SCRATCH: RefCell<Scratch> = RefCell::new(Scratch::default());
    }

    /// # Safety
    /// See `include/eidolith_frame_v1.h`.
    #[no_mangle]
    pub unsafe extern "C" fn eidolith_frame_v1(
        packet: *const u8,
        packet_len: usize,
        output: *mut u8,
        output_cap: usize,
    ) -> i32 {
        if packet.is_null()
            || output.is_null()
            || packet_len > isize::MAX as usize
            || output_cap > isize::MAX as usize
        {
            return BAD_BUFFER;
        }
        let src = packet as usize;
        let dst = output as usize;
        let (Some(src_end), Some(dst_end)) = (src.checked_add(packet_len), dst.checked_add(output_cap))
        else {
            return BAD_BUFFER;
        };
        if output_cap != 0 && packet_len != 0 && src < dst_end && dst < src_end {
            return BAD_BUFFER;
        }
        if !(PACKET_HEADER_LEN..=MAX_EDL).contains(&packet_len) {
            return BAD_PACKET;
        }
        if output_cap < EDF_HEADER {
            return OUTPUT_TOO_SMALL;
        }
        let input = unsafe { slice::from_raw_parts(packet, packet_len) };
        let result = catch_unwind(AssertUnwindSafe(|| {
            SCRATCH
                .try_with(|slot| {
                    let mut held = slot.try_borrow_mut().map_err(|_| INTERNAL)?;
                    let scratch = &mut *held;
                    let frame = scratch.builder.prepare_packet(input).map_err(|err| {
                        if err == FrameError::Allocation { INTERNAL } else { BAD_PACKET }
                    })?;
                    serialize(frame, &mut scratch.wire, output_cap)?;
                    let written = scratch.wire.len();
                    unsafe { ptr::copy_nonoverlapping(scratch.wire.as_ptr(), output, written) };
                    Ok(written as i32)
                })
                .map_err(|_| INTERNAL)?
        }));
        match result {
            Ok(Ok(written)) => written,
            Ok(Err(code)) => code,
            Err(payload) => {
                std::mem::forget(payload);
                INTERNAL
            }
        }
    }

    fn serialize(frame: &Frame, wire: &mut Vec<u8>, out_cap: usize) -> Result<(), i32> {
        let count = frame.materials().len();
        let mut offsets = [0u16; 7];
        for (i, material) in Material::DRAW_ORDER.iter().copied().enumerate() {
            offsets[i + 1] = offsets[i]
                .checked_add(u16::try_from(frame.batch(material).len()).map_err(|_| INTERNAL)?)
                .ok_or(INTERNAL)?;
        }
        let draws = offsets[6];
        let written = EDF_HEADER + count + 2 * usize::from(draws);
        if written > MAX_EDF || usize::from(draws) > count {
            return Err(INTERNAL);
        }
        if written > out_cap {
            return Err(OUTPUT_TOO_SMALL);
        }
        wire.clear();
        if wire.capacity() < written {
            let target = written.max(wire.capacity().saturating_mul(2)).min(MAX_EDF);
            wire.try_reserve_exact(target).map_err(|_| INTERNAL)?;
        }
        let view = frame.viewport();
        wire.extend_from_slice(b"EDF1");
        wire.extend_from_slice(&view.width.to_le_bytes());
        wire.extend_from_slice(&view.height.to_le_bytes());
        wire.extend_from_slice(&view.left.to_le_bytes());
        wire.extend_from_slice(&view.top.to_le_bytes());
        wire.extend_from_slice(&u16::try_from(count).map_err(|_| INTERNAL)?.to_le_bytes());
        wire.extend_from_slice(&draws.to_le_bytes());
        for offset in offsets {
            wire.extend_from_slice(&offset.to_le_bytes());
        }
        wire.extend(frame.materials().iter().map(|material| *material as u8));
        let start = wire.len();
        if start != EDF_HEADER + count {
            return Err(INTERNAL);
        }
        wire.resize(written, 0);
        let mut remaining = &mut wire[start..];
        for material in Material::DRAW_ORDER {
            let batch = frame.batch(material);
            let (bytes, tail) = remaining.split_at_mut(2 * batch.len());
            for (dst, local) in bytes.chunks_exact_mut(2).zip(batch) {
                dst.copy_from_slice(&local.to_le_bytes());
            }
            remaining = tail;
        }
        if !remaining.is_empty() {
            return Err(INTERNAL);
        }
        Ok(())
    }
}

#[cfg(feature = "legacy-subsystems")]
pub use frame_v1_impl::eidolith_frame_v1;
