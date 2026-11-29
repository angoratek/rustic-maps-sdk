//! Overlay assembly bench.
//!
//! Measures `overlay_triangle_vertices_for_layers` — the per-frame path that
//! turns every styled overlay into clip-space triangles — across overlay
//! counts, splitting filled polygons from route polylines so the
//! ear-clipping cost and the stroke-thickening cost are visible separately.
//!
//! The settled z7-shaped frame this crate's other bench records carries 46k
//! overlays; the sweep covers a tenth of that and the recorded scale, so a
//! change to tessellation or to the styled-geometry cache shows up against a
//! baseline instead of only in a gesture.
//!
//! Native-only: benches are never part of the wasm gate.

use criterion::measurement::WallTime;
use criterion::{BenchmarkGroup, BenchmarkId, Criterion, criterion_group, criterion_main};
use geospatial_types::GeographicCoordinate;
use rustic_maps_rendering::camera::{MapCamera, ViewportPixels};
use rustic_maps_rendering::overlay::overlay_triangle_vertices_for_layers;
use rustic_maps_rendering::{FilledPolygonOverlay, MapOverlay, RoutePolylineOverlay};
use std::hint::black_box;

/// The overlay counts the sweep builds: a tenth of the recorded settled
/// frame and the recorded frame itself.
const BENCHMARK_OVERLAY_COUNTS: [usize; 2] = [4_600, 46_000];

/// Points per benchmark ring or polyline: the recorded frame's overlays
/// average about this many vertices.
const BENCHMARK_RING_POINT_COUNT: usize = 16;

/// The field of view the surface passes for every frame.
const BENCHMARK_FIELD_OF_VIEW_DEGREES: f64 = 60.0;

/// The device pixel ratio a standard-resolution surface requests.
const BENCHMARK_DEVICE_PIXEL_RATIO: f64 = 1.0;

/// The camera the recorded benchmark frames are rendered at: downtown
/// Sacramento, a settled z7 pose, north-up and top-down.
fn benchmark_camera() -> MapCamera {
    MapCamera::new(
        GeographicCoordinate::from_degrees(38.579, -121.493)
            .expect("the benchmark camera centre is a valid coordinate"),
        7.0,
        0.0,
        0.0,
    )
}

/// A ring of `BENCHMARK_RING_POINT_COUNT` points around one offset centre.
fn benchmark_ring(overlay_index: usize) -> Vec<GeographicCoordinate> {
    let longitude_offset = (overlay_index % 64) as f64 * 0.000_2;
    let latitude_offset = (overlay_index / 64) as f64 * 0.000_2;
    let latitude = 38.57 + latitude_offset;
    let longitude = -121.52 + longitude_offset;
    (0..BENCHMARK_RING_POINT_COUNT)
        .map(|point_index| {
            let angle =
                std::f64::consts::TAU * point_index as f64 / BENCHMARK_RING_POINT_COUNT as f64;
            GeographicCoordinate::from_degrees(
                latitude + angle.sin() * 0.000_5,
                longitude + angle.cos() * 0.000_5,
            )
            .expect("the benchmark coordinates are valid")
        })
        .collect()
}

/// `overlay_count` filled polygons with stable, non-degenerate rings.
fn filled_polygon_overlays(overlay_count: usize) -> Vec<MapOverlay> {
    (0..overlay_count)
        .map(|overlay_index| {
            MapOverlay::FilledPolygon(FilledPolygonOverlay::new(benchmark_ring(overlay_index)))
        })
        .collect()
}

/// `overlay_count` route polylines, whose strokes thicken in camera space.
fn route_polyline_overlays(overlay_count: usize) -> Vec<MapOverlay> {
    (0..overlay_count)
        .map(|overlay_index| {
            MapOverlay::RoutePolyline(RoutePolylineOverlay::new(benchmark_ring(overlay_index)))
        })
        .collect()
}

/// Benches one overlay list through the assembly path.
fn bench_assembly(group: &mut BenchmarkGroup<'_, WallTime>, overlays: Vec<MapOverlay>) {
    let camera = benchmark_camera();
    let viewport = ViewportPixels::new(640.0, 480.0).expect("the benchmark viewport is valid");
    let overlay_count = overlays.len();
    let overlay_layers: Vec<&[MapOverlay]> = vec![overlays.as_slice()];
    group.bench_with_input(
        BenchmarkId::from_parameter(overlay_count),
        &(),
        |bencher, _| {
            bencher.iter(|| {
                overlay_triangle_vertices_for_layers(
                    black_box(&camera),
                    black_box(&viewport),
                    BENCHMARK_FIELD_OF_VIEW_DEGREES,
                    black_box(&overlay_layers),
                    black_box(BENCHMARK_DEVICE_PIXEL_RATIO),
                )
            });
        },
    );
}

/// Group: overlay assembly over the recorded frame's count, per overlay kind.
fn benchmark_overlay_assembly_group(criterion: &mut Criterion) {
    for (overlay_kind, build_overlays) in [
        (
            "filled_polygon",
            filled_polygon_overlays as fn(usize) -> Vec<MapOverlay>,
        ),
        ("route_polyline", route_polyline_overlays),
    ] {
        let mut group = criterion.benchmark_group(format!("overlay_assembly_{overlay_kind}"));
        for overlay_count in BENCHMARK_OVERLAY_COUNTS {
            bench_assembly(&mut group, build_overlays(overlay_count));
        }
        group.finish();
    }
}

criterion_group!(
    name = overlay_assembly_benchmarks;
    config = Criterion::default();
    targets = benchmark_overlay_assembly_group
);
criterion_main!(overlay_assembly_benchmarks);
