//! Reuse behavior of the shared upload slots: the first upload allocates,
//! an identical second upload (the next frame's same draw list) allocates
//! nothing, and only a payload larger than the slot's high-water capacity
//! grows it.
//!
//! The native surface's frame path is window-backed and cannot run headless,
//! so this exercises the exact slot the surface and the browser canvas write
//! their per-frame draw lists through. Skips gracefully when no graphics
//! adapter is available, as the other GPU tests do.

use rustic_maps_rendering::reusable_upload_buffer::ReusableUploadBuffer;
use rustic_maps_rendering::{GraphicsContextSource, WgpuGraphicsContextSource};

/// Bytes in the generated draw-list payload: a whole number of 4-byte upload
/// alignments, so the slot's capacity is the payload size itself.
const PAYLOAD_BYTES: usize = 256;

#[test]
fn an_identical_second_frame_upload_allocates_no_buffer() {
    let graphics_context = match WgpuGraphicsContextSource.request_graphics_context() {
        Ok(graphics_context) => {
            println!(
                "uploading on backend {:?} with adapter {:?}",
                graphics_context.adapter_information.backend,
                graphics_context.adapter_information.name
            );
            graphics_context
        }
        Err(error) => {
            println!("skipping upload reuse test: no graphics adapter available ({error})");
            return;
        }
    };
    let payload = vec![0u8; PAYLOAD_BYTES];
    let mut slot = ReusableUploadBuffer::default();

    // The first frame allocates the slot once.
    let first_buffer = slot.upload(
        &graphics_context.device,
        &graphics_context.queue,
        "rustic-maps-rendering-test-reuse-vertices",
        wgpu::BufferUsages::VERTEX,
        &payload,
    );
    assert_eq!(slot.allocation_count(), 1);

    // The identical second frame writes into that allocation.
    let second_buffer = slot.upload(
        &graphics_context.device,
        &graphics_context.queue,
        "rustic-maps-rendering-test-reuse-vertices",
        wgpu::BufferUsages::VERTEX,
        &payload,
    );
    assert_eq!(
        slot.allocation_count(),
        1,
        "an identical second frame must reuse its buffer instead of allocating"
    );
    assert_eq!(first_buffer.size(), second_buffer.size());

    // A payload beyond the high-water capacity grows the slot exactly once.
    slot.upload(
        &graphics_context.device,
        &graphics_context.queue,
        "rustic-maps-rendering-test-reuse-vertices",
        wgpu::BufferUsages::VERTEX,
        &vec![0u8; PAYLOAD_BYTES * 4],
    );
    assert_eq!(
        slot.allocation_count(),
        2,
        "an outgrown payload allocates a replacement exactly once"
    );
}
