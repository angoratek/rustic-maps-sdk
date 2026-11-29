//! Tests for the golden regeneration guard itself: a matching regeneration
//! passes, and a differing one is reported with the fixture name and the byte
//! difference.
//!
//! These tests exercise the comparison directly, so they need no graphics
//! adapter and run on every machine.

mod common;

use common::golden::compare_regenerated_bytes;

/// Encodes a small RGBA probe image as PNG bytes.
///
/// `changed_pixel` selects where the probe differs from its twin; `None`
/// leaves the pixels identical.
fn encode_probe(changed_pixel: Option<(u32, u32)>) -> Vec<u8> {
    let width_pixels = 2u32;
    let height_pixels = 2u32;
    let mut rgba = vec![
        10u8, 20, 30, 255, 40, 50, 60, 255, 70, 80, 90, 255, 100, 110, 120, 255,
    ];
    if let Some((x, y)) = changed_pixel {
        let pixel_index = (y * width_pixels + x) as usize;
        rgba[pixel_index * 4] = rgba[pixel_index * 4].wrapping_add(1);
    }
    let mut png_bytes = Vec::new();
    use image::ImageEncoder as _;
    image::codecs::png::PngEncoder::new(&mut png_bytes)
        .write_image(
            &rgba,
            width_pixels,
            height_pixels,
            image::ExtendedColorType::Rgba8,
        )
        .expect("the probe image encodes as PNG");
    png_bytes
}

#[test]
fn a_matching_regeneration_passes_the_guard() {
    let committed_bytes = encode_probe(None);
    let regenerated_bytes = encode_probe(None);
    assert_eq!(
        compare_regenerated_bytes("probe_golden.png", &committed_bytes, &regenerated_bytes),
        Ok(())
    );
}

#[test]
fn a_differing_regeneration_is_reported_with_the_fixture_and_the_byte_difference() {
    let committed_bytes = encode_probe(None);
    let regenerated_bytes = encode_probe(Some((1, 1)));
    let difference =
        compare_regenerated_bytes("probe_golden.png", &committed_bytes, &regenerated_bytes)
            .expect_err("a changed pixel must fail the guard");

    assert!(
        difference.contains("probe_golden.png"),
        "the report names the fixture: {difference}"
    );
    assert!(
        difference.contains("first differing byte at offset"),
        "the report names the first differing byte: {difference}"
    );
    assert!(
        difference.contains("decoded 2x2") && difference.contains("per-channel"),
        "the report names the decoded-pixel spread: {difference}"
    );
    assert!(
        difference.contains("differing region x 1..=1, y 1..=1"),
        "the report names the differing region: {difference}"
    );
}

#[test]
fn a_regeneration_of_a_different_length_is_reported() {
    let committed_bytes = encode_probe(None);
    let mut regenerated_bytes = committed_bytes.clone();
    regenerated_bytes.truncate(committed_bytes.len() - 1);
    let difference =
        compare_regenerated_bytes("truncated_golden.png", &committed_bytes, &regenerated_bytes)
            .expect_err("a truncated PNG must fail the guard");
    assert!(
        difference.contains("truncated_golden.png") && difference.contains("bytes"),
        "the report names the fixture and the byte difference: {difference}"
    );
}
