//! Golden-image comparison shared by the render harnesses.
//!
//! Eight integration harnesses render a scene into a [`CapturedFrame`] and
//! compare the pixels against a committed PNG under
//! `fixtures/render/golden/`. They share this module so the fixture path, the
//! tolerance model, the deliberate regeneration and the drift message behave
//! identically everywhere.
//!
//! A comparison is deliberately tolerant, never pixel-exact: GPUs differ in
//! sampler behavior. A frame passes when both its mean absolute per-channel
//! error and its fraction of outlier pixels stay within its
//! [`GoldenTolerance`].
//!
//! A missing fixture fails the test unless `UPDATE_GOLDENS=1` is set; only
//! then is the fixture written from the captured frame, for review and commit.
//! An existing fixture is always compared, never silently rewritten.
//!
//! `UPDATE_GOLDENS=check` verifies that regeneration is byte-identical to the
//! committed fixture instead. The regenerated PNG is written below
//! [`regeneration_directory`] (a temporary directory by default, overridable
//! with `GOLDEN_REGENERATION_DIRECTORY`), never over a committed file, and a
//! byte difference fails the test naming the fixture, the first differing
//! byte and the decoded-pixel spread. Use it on the reference machine that
//! produced the committed fixtures: it is a local check, not a CI check,
//! because another GPU and driver legitimately render different pixels and
//! another encoder build legitimately produces different PNG bytes.
//!
//! Regeneration is deterministic run to run on one machine: two consecutive
//! check-mode runs wrote byte-identical PNGs for all twenty-five fixtures.
//! The committed bytes are not all reproduced on the machine these
//! measurements were taken: four fixtures regenerate to different pixels
//! while the other twenty-one are byte-identical. Because a different encoder
//! build would have changed every fixture, the difference is in the rendered
//! pixels, not the PNG encoding. The four differ only in antialiased glyph and
//! line coverage (the alpha channel never differs), the signature of GPU
//! sampler and rasterization differences; a renderer change confined to the
//! same paths cannot be excluded without a second machine. The measured
//! spread was:
//!
//! | Scene | Differing pixels | Mean absolute channel error | Max channel error R/G/B/A | Outlier fraction |
//! |---|---|---|---|---|
//! | demotiles z2 | 2634 (0.01005) | 0.352057 | 190/163/146/0 | 0.00929 |
//! | place labels | 5420 (0.02068) | 0.709069 | 225/167/159/0 | 0.01307 |
//! | road names | 7787 (0.02971) | 0.976146 | 174/169/160/0 | 0.01978 |
//! | route line | 1 (0.00000) | 0.000319 | 163/91/81/0 | 0.00000 |
//!
//! [`GoldenTolerance::STANDARD`] keeps its limits; the road-name scene sits
//! closest to the outlier-fraction limit.

use rustic_maps_rendering::CapturedFrame;
use std::path::{Path, PathBuf};

/// Directory of the golden fixtures, relative to the crate manifest.
pub const GOLDEN_DIRECTORY: &str = "fixtures/render/golden";

/// Environment variable that requests deliberate fixture regeneration.
pub const UPDATE_GOLDENS_VARIABLE: &str = "UPDATE_GOLDENS";

/// Value of [`UPDATE_GOLDENS_VARIABLE`] that requests regeneration.
pub const UPDATE_GOLDENS_REQUESTED_VALUE: &str = "1";

/// Value of [`UPDATE_GOLDENS_VARIABLE`] that requests a byte comparison of a
/// fresh regeneration against the committed fixture, without writing it.
pub const UPDATE_GOLDENS_CHECK_VALUE: &str = "check";

/// Environment variable that redirects check-mode output away from the
/// system temporary directory.
pub const GOLDEN_REGENERATION_DIRECTORY_VARIABLE: &str = "GOLDEN_REGENERATION_DIRECTORY";

/// Number of channels in a captured RGBA pixel.
const PIXEL_CHANNELS: usize = 4;

/// Channel names in RGBA order, used by the check-mode difference report.
const CHANNEL_NAMES: [&str; PIXEL_CHANNELS] = ["R", "G", "B", "A"];

/// The tolerated difference between a rendered frame and its golden fixture.
#[derive(Clone, Copy, Debug)]
pub struct GoldenTolerance {
    /// Mean absolute per-channel error tolerated, on the 0..255 scale.
    pub mean_absolute_error: f64,
    /// Per-pixel maximum channel error above which a pixel is an outlier.
    pub outlier_channel_error: f64,
    /// Fraction of pixels that may be outliers.
    pub outlier_pixel_fraction: f64,
}

impl GoldenTolerance {
    /// The tolerance every render harness uses.
    ///
    /// Sampler differences gather along tile edges and steep gradients, never
    /// across the whole frame, so a small outlier fraction passes while the
    /// mean error stays close to zero. The measured spread across the four
    /// scenes that differ between machines, and the per-machine determinism
    /// result, are recorded in the module documentation.
    pub const STANDARD: Self = Self {
        mean_absolute_error: 2.0,
        outlier_channel_error: 24.0,
        outlier_pixel_fraction: 0.02,
    };
}

/// Whether this run requests deliberate golden regeneration.
pub fn golden_regeneration_is_requested() -> bool {
    std::env::var(UPDATE_GOLDENS_VARIABLE)
        .is_ok_and(|value| value == UPDATE_GOLDENS_REQUESTED_VALUE)
}

/// Whether this run requests a check that regeneration is byte-identical to
/// the committed fixture.
pub fn golden_check_is_requested() -> bool {
    std::env::var(UPDATE_GOLDENS_VARIABLE).is_ok_and(|value| value == UPDATE_GOLDENS_CHECK_VALUE)
}

/// Directory a check-mode run writes regenerated frames into.
///
/// `GOLDEN_REGENERATION_DIRECTORY` selects it; otherwise it is a
/// process-specific directory below the system temporary directory, so
/// concurrent test binaries do not collide.
pub fn regeneration_directory() -> PathBuf {
    match std::env::var_os(GOLDEN_REGENERATION_DIRECTORY_VARIABLE) {
        Some(directory) => PathBuf::from(directory),
        None => std::env::temp_dir().join(format!(
            "rustic-maps-golden-regeneration-{}",
            std::process::id()
        )),
    }
}

/// Absolute path of the named golden fixture.
pub fn golden_path(golden_file_name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(GOLDEN_DIRECTORY)
        .join(golden_file_name)
}

/// Compares a captured frame against its golden fixture.
///
/// With `UPDATE_GOLDENS=check` the frame is written below
/// [`regeneration_directory`] and compared byte-for-byte with the committed
/// fixture; the committed file is never written.
///
/// Otherwise a missing fixture fails the test unless `UPDATE_GOLDENS=1` is
/// set; only then is it written from the captured frame and the run returns.
/// An existing fixture is read and compared with `tolerance`. A drift beyond
/// the tolerance fails with one message naming the fixture path, the
/// differing-pixel count and the tolerance that applied.
pub fn compare_or_create_golden(
    captured_frame: &CapturedFrame,
    golden_file_name: &str,
    scene_description: &str,
    tolerance: GoldenTolerance,
) {
    if golden_check_is_requested() {
        check_regeneration_matches_committed(captured_frame, golden_file_name, scene_description);
        return;
    }

    let golden_path = golden_path(golden_file_name);
    if !golden_path.exists() {
        if !golden_regeneration_is_requested() {
            panic!(
                "golden fixture for {scene_description} is missing at {golden_path:?}; regenerate \
                 deliberately with UPDATE_GOLDENS=1 and commit the result"
            );
        }
        write_golden(&golden_path, captured_frame);
        println!(
            "golden fixture for {scene_description} was missing; wrote {golden_path:?} because \
             UPDATE_GOLDENS=1 is set - review and commit it"
        );
        return;
    }

    let golden_image = image::open(&golden_path)
        .unwrap_or_else(|error| panic!("golden fixture {golden_path:?} is unreadable: {error}"))
        .to_rgba8();
    assert_eq!(
        (golden_image.width(), golden_image.height()),
        (captured_frame.width_pixels, captured_frame.height_pixels),
        "golden fixture {golden_path:?} has a different size than the rendered frame"
    );

    let golden_bytes = golden_image.as_raw();
    let pixel_count = captured_frame.width_pixels * captured_frame.height_pixels;
    let mut absolute_error_sum: f64 = 0.0;
    let mut differing_pixel_count: u64 = 0;
    for (captured_pixel, golden_pixel) in captured_frame
        .rgba_bytes
        .as_chunks::<PIXEL_CHANNELS>()
        .0
        .iter()
        .zip(golden_bytes.as_chunks::<PIXEL_CHANNELS>().0)
    {
        let mut pixel_maximum_error: f64 = 0.0;
        for channel in 0..PIXEL_CHANNELS {
            let channel_error = f64::from(captured_pixel[channel].abs_diff(golden_pixel[channel]));
            absolute_error_sum += channel_error;
            pixel_maximum_error = pixel_maximum_error.max(channel_error);
        }
        if pixel_maximum_error > tolerance.outlier_channel_error {
            differing_pixel_count += 1;
        }
    }

    let mean_absolute_error = absolute_error_sum / (f64::from(pixel_count) * PIXEL_CHANNELS as f64);
    let outlier_pixel_fraction = differing_pixel_count as f64 / f64::from(pixel_count);
    println!(
        "{scene_description}: mean absolute channel error {mean_absolute_error:.4} \
         (limit {}), outlier fraction {outlier_pixel_fraction:.5} (limit {})",
        tolerance.mean_absolute_error, tolerance.outlier_pixel_fraction
    );
    assert!(
        mean_absolute_error <= tolerance.mean_absolute_error
            && outlier_pixel_fraction <= tolerance.outlier_pixel_fraction,
        "golden mismatch for {scene_description} at {golden_path:?}: \
         {differing_pixel_count} of {pixel_count} pixels differ by more than \
         {} channel levels (fraction {outlier_pixel_fraction:.5}, limit {}); \
         mean absolute channel error {mean_absolute_error:.4} (limit {})",
        tolerance.outlier_channel_error,
        tolerance.outlier_pixel_fraction,
        tolerance.mean_absolute_error
    );
}

/// Regenerates a frame below [`regeneration_directory`] and fails unless the
/// bytes equal the committed fixture.
fn check_regeneration_matches_committed(
    captured_frame: &CapturedFrame,
    golden_file_name: &str,
    scene_description: &str,
) {
    let golden_path = golden_path(golden_file_name);
    let regenerated_path = regeneration_directory().join(golden_file_name);
    write_golden(&regenerated_path, captured_frame);

    let committed_bytes = std::fs::read(&golden_path).unwrap_or_else(|error| {
        panic!(
            "cannot check regeneration for {scene_description}: the committed fixture \
             {golden_path:?} is unreadable: {error}"
        )
    });
    let regenerated_bytes = std::fs::read(&regenerated_path).unwrap_or_else(|error| {
        panic!(
            "cannot read the regenerated frame for {scene_description} at \
             {regenerated_path:?}: {error}"
        )
    });

    match compare_regenerated_bytes(golden_file_name, &committed_bytes, &regenerated_bytes) {
        Ok(()) => {
            println!("{scene_description}: regeneration is byte-identical to {golden_path:?}")
        }
        Err(difference) => panic!(
            "{difference}\nthe regenerated frame was kept at {regenerated_path:?}; a byte \
             difference here is expected on a machine other than the reference machine that \
             produced the committed fixtures"
        ),
    }
}

/// Compares a regenerated PNG with its committed fixture.
///
/// Returns `Ok(())` only when the two byte slices are identical. A difference
/// returns a message naming the fixture, the file sizes, the first differing
/// byte offset and, when both sides decode, the per-channel error spread and
/// the bounding box of the differing pixels.
pub fn compare_regenerated_bytes(
    golden_file_name: &str,
    committed_bytes: &[u8],
    regenerated_bytes: &[u8],
) -> Result<(), String> {
    if committed_bytes == regenerated_bytes {
        return Ok(());
    }

    let mut difference = format!(
        "regenerated golden {golden_file_name} differs from the committed fixture: committed \
         {} bytes, regenerated {} bytes",
        committed_bytes.len(),
        regenerated_bytes.len()
    );
    if let Some(first_differing_offset) = committed_bytes
        .iter()
        .zip(regenerated_bytes)
        .position(|(committed, regenerated)| committed != regenerated)
    {
        difference.push_str(&format!(
            "; first differing byte at offset {first_differing_offset}"
        ));
    }
    difference.push_str("; ");
    difference.push_str(&decoded_difference_summary(
        committed_bytes,
        regenerated_bytes,
    ));
    Err(difference)
}

/// Describes the decoded-pixel difference between two PNG byte slices.
///
/// An undecodable side or a size mismatch is reported as such, so the caller
/// still receives the byte-level evidence.
fn decoded_difference_summary(committed_bytes: &[u8], regenerated_bytes: &[u8]) -> String {
    let committed = image::load_from_memory(committed_bytes).map(|image| image.to_rgba8());
    let regenerated = image::load_from_memory(regenerated_bytes).map(|image| image.to_rgba8());
    let (committed, regenerated) = match (committed, regenerated) {
        (Ok(committed), Ok(regenerated)) => (committed, regenerated),
        (committed, regenerated) => {
            return format!(
                "decoded image unavailable (committed decodes: {}, regenerated decodes: {})",
                committed.is_ok(),
                regenerated.is_ok()
            );
        }
    };
    if committed.dimensions() != regenerated.dimensions() {
        return format!(
            "decoded sizes differ: committed {}x{}, regenerated {}x{}",
            committed.width(),
            committed.height(),
            regenerated.width(),
            regenerated.height()
        );
    }

    let (width, height) = committed.dimensions();
    let pixel_count = u64::from(width) * u64::from(height);
    let outlier_threshold = GoldenTolerance::STANDARD.outlier_channel_error as u8;
    let mut channel_error_sum = [0u64; PIXEL_CHANNELS];
    let mut channel_error_max = [0u8; PIXEL_CHANNELS];
    let mut differing_pixels: u64 = 0;
    let mut outlier_pixels: u64 = 0;
    let mut differing_bounds: Option<(u32, u32, u32, u32)> = None;

    for (pixel_index, (committed_pixel, regenerated_pixel)) in
        committed.pixels().zip(regenerated.pixels()).enumerate()
    {
        let x = (pixel_index as u32) % width;
        let y = (pixel_index as u32) / width;
        let mut pixel_differs = false;
        let mut pixel_maximum_error: u8 = 0;
        for channel in 0..PIXEL_CHANNELS {
            let channel_error = committed_pixel[channel].abs_diff(regenerated_pixel[channel]);
            channel_error_sum[channel] += u64::from(channel_error);
            channel_error_max[channel] = channel_error_max[channel].max(channel_error);
            pixel_maximum_error = pixel_maximum_error.max(channel_error);
            pixel_differs = pixel_differs || channel_error != 0;
        }
        if pixel_differs {
            differing_pixels += 1;
            differing_bounds = Some(match differing_bounds {
                Some((minimum_x, minimum_y, maximum_x, maximum_y)) => (
                    minimum_x.min(x),
                    minimum_y.min(y),
                    maximum_x.max(x),
                    maximum_y.max(y),
                ),
                None => (x, y, x, y),
            });
        }
        if pixel_maximum_error > outlier_threshold {
            outlier_pixels += 1;
        }
    }

    if differing_pixels == 0 {
        return format!(
            "decoded {width}x{height} pixels are identical, so only the PNG encoding differs"
        );
    }

    let absolute_error_sum: u64 = channel_error_sum.iter().sum();
    let mean_absolute_error =
        absolute_error_sum as f64 / (pixel_count * PIXEL_CHANNELS as u64) as f64;
    let outlier_pixel_fraction = outlier_pixels as f64 / pixel_count as f64;
    let per_channel = (0..PIXEL_CHANNELS)
        .map(|channel| {
            format!(
                "{} mean {:.4} max {}",
                CHANNEL_NAMES[channel],
                channel_error_sum[channel] as f64 / pixel_count as f64,
                channel_error_max[channel]
            )
        })
        .collect::<Vec<_>>()
        .join(", ");
    let (minimum_x, minimum_y, maximum_x, maximum_y) =
        differing_bounds.expect("a differing pixel established the bounding box");

    format!(
        "decoded {width}x{height}: {differing_pixels} of {pixel_count} pixels differ (fraction \
         {:.5}); mean absolute channel error {mean_absolute_error:.6}; maximum channel error {}; \
         per-channel {per_channel}; {outlier_pixels} outlier pixels above {outlier_threshold} \
         channel levels (fraction {outlier_pixel_fraction:.5}); differing region x \
         {minimum_x}..={maximum_x}, y {minimum_y}..={maximum_y}",
        differing_pixels as f64 / pixel_count as f64,
        channel_error_max.iter().copied().max().unwrap_or(0)
    )
}

/// Writes the captured frame as its golden fixture, creating its directory.
fn write_golden(golden_path: &Path, captured_frame: &CapturedFrame) {
    std::fs::create_dir_all(
        golden_path
            .parent()
            .expect("the golden fixture path has a parent directory"),
    )
    .expect("the golden fixture directory is writable");
    image::save_buffer(
        golden_path,
        &captured_frame.rgba_bytes,
        captured_frame.width_pixels,
        captured_frame.height_pixels,
        image::ColorType::Rgba8,
    )
    .expect("the golden fixture is written deterministically");
}
