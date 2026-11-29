//! A vertex or index buffer written from CPU bytes every frame without
//! reallocating in steady state.
//!
//! A renderer that creates a fresh `wgpu` buffer per draw list pays an
//! allocation and a bind-group rebind every frame even when the payload's size
//! never changes. [`ReusableUploadBuffer`] keeps one allocation and grows it
//! only when a payload outgrows its capacity, so a steady frame writes into an
//! existing buffer. The same type backs the native surface renderer and the
//! browser canvas, which consume the identical per-frame upload pattern.

use wgpu::{Device, Queue};

/// Alignment every upload payload and buffer size must observe: the `wgpu`
/// copy alignment, which `queue.write_buffer` enforces on both the offset and
/// the payload length.
pub const UPLOAD_BUFFER_ALIGNMENT_BYTES: u64 = 4;

/// Factor a reusable upload buffer grows by when a payload outgrows it, so
/// repeated small growths cost a logarithmic number of allocations instead of
/// one per frame.
pub const UPLOAD_BUFFER_GROWTH_FACTOR: u64 = 2;

/// A vertex or index buffer written from CPU-side bytes every frame. The
/// allocation is created on the first upload and grown only when a payload
/// outgrows its capacity, so a steady-state frame writes into an existing
/// buffer rather than creating one; the capacity is the high-water mark of
/// every payload the slot has carried.
#[derive(Default)]
pub struct ReusableUploadBuffer {
    /// The allocation; absent until the first upload because `wgpu` buffers
    /// cannot be zero-sized.
    buffer: Option<wgpu::Buffer>,
    /// Capacity of `buffer` in bytes, always a multiple of
    /// [`UPLOAD_BUFFER_ALIGNMENT_BYTES`].
    capacity_bytes: u64,
    /// How many allocations this slot has made, reported in the frame
    /// statistics so a steady frame's zero-allocation property stays
    /// observable.
    allocations: usize,
}

impl ReusableUploadBuffer {
    /// Writes `contents` into the slot's buffer, growing the allocation when
    /// the payload no longer fits, and returns the buffer ready to bind.
    /// `label` and `usage` apply only when the allocation is created or
    /// replaced.
    pub fn upload(
        &mut self,
        device: &Device,
        queue: &Queue,
        label: &'static str,
        usage: wgpu::BufferUsages,
        contents: &[u8],
    ) -> wgpu::Buffer {
        let required_bytes = rounded_up_to_upload_alignment(contents.len() as u64)
            .max(UPLOAD_BUFFER_ALIGNMENT_BYTES);
        let buffer = match &self.buffer {
            Some(buffer) if self.capacity_bytes >= required_bytes => buffer.clone(),
            _ => {
                let capacity_bytes = required_bytes.max(
                    self.capacity_bytes
                        .saturating_mul(UPLOAD_BUFFER_GROWTH_FACTOR),
                );
                let buffer = device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some(label),
                    size: capacity_bytes,
                    usage: usage | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                self.buffer = Some(buffer.clone());
                self.capacity_bytes = capacity_bytes;
                self.allocations += 1;
                buffer
            }
        };
        // The encoders emit aligned payloads; only a future encoder handing
        // over a ragged tail needs the padding, and doing it here keeps the
        // write valid instead of failing validation.
        if contents.len() as u64 == required_bytes {
            queue.write_buffer(&buffer, 0, contents);
        } else {
            let mut padded_contents = contents.to_vec();
            padded_contents.resize(required_bytes as usize, 0);
            queue.write_buffer(&buffer, 0, &padded_contents);
        }
        buffer
    }

    /// How many allocations this slot has made: zero before the first upload
    /// and unchanged by every upload its capacity already covers. Exposed so
    /// frame statistics and tests can prove a steady frame allocates nothing.
    pub fn allocation_count(&self) -> usize {
        self.allocations
    }

    /// The slot's current allocation, absent until the first upload. Exposed
    /// so a renderer can replay the last frame's draw list.
    pub fn buffer(&self) -> Option<&wgpu::Buffer> {
        self.buffer.as_ref()
    }
}

/// Rounds `bytes` up to the next multiple of [`UPLOAD_BUFFER_ALIGNMENT_BYTES`],
/// returning it unchanged when it already is one.
fn rounded_up_to_upload_alignment(bytes: u64) -> u64 {
    let remainder = bytes % UPLOAD_BUFFER_ALIGNMENT_BYTES;
    if remainder == 0 {
        bytes
    } else {
        bytes + (UPLOAD_BUFFER_ALIGNMENT_BYTES - remainder)
    }
}

#[cfg(test)]
mod tests {
    use super::{UPLOAD_BUFFER_ALIGNMENT_BYTES, rounded_up_to_upload_alignment};

    #[test]
    fn alignment_rounds_only_ragged_tails() {
        assert_eq!(
            rounded_up_to_upload_alignment(UPLOAD_BUFFER_ALIGNMENT_BYTES),
            UPLOAD_BUFFER_ALIGNMENT_BYTES
        );
        assert_eq!(
            rounded_up_to_upload_alignment(UPLOAD_BUFFER_ALIGNMENT_BYTES * 3),
            UPLOAD_BUFFER_ALIGNMENT_BYTES * 3
        );
        assert_eq!(rounded_up_to_upload_alignment(0), 0);
        assert_eq!(
            rounded_up_to_upload_alignment(UPLOAD_BUFFER_ALIGNMENT_BYTES + 1),
            UPLOAD_BUFFER_ALIGNMENT_BYTES * 2
        );
    }
}
