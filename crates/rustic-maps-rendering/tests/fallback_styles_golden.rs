//! Golden frames for the per-schema fallback style documents.
//!
//! The committed `streets-light` and `omv-light` documents are this project's
//! own fallback palettes for tilesets whose provider terms refuse a hosted
//! style document. Each scene paints the committed neutral tile that carries
//! its schema's source layers through the shared [`VectorBaseScheduler`], so
//! the frame proves the document parses, selects and draws without touching a
//! network.
//!
//! Comparison is tolerant in the same way as the other goldens: GPUs differ in
//! sampler behavior. A missing golden is written deliberately with
//! `UPDATE_GOLDENS=1`; the test skips when no graphics adapter exists.

mod common;

use async_trait::async_trait;
use common::golden::{GoldenTolerance, compare_or_create_golden};
use geospatial_traits::{VectorTileProvider, VectorTileSourceDescriptor};
use geospatial_types::{GeographicCoordinate, SDKError, VectorTileData};
use rustic_maps_rendering::vector_base::VectorBaseScheduler;
use rustic_maps_rendering::vector_style::{
    VECTOR_STYLE_ID_OMV_LIGHT, VECTOR_STYLE_ID_STREETS_LIGHT,
};
use rustic_maps_rendering::{
    CapturedFrame, DEFAULT_FIELD_OF_VIEW_DEGREES, GraphicsContextSource, HeadlessTileRenderer,
    MapCamera, TileKey, TileTexturePool, ViewportPixels, WgpuGraphicsContextSource,
};
use rustic_maps_test_support::square_viewport;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

/// The streets-schema fixture tile's address.
const STREETS_TILE_KEY: TileKey = TileKey {
    tile_x: 2661,
    tile_y: 6286,
    zoom_level: 14,
};
/// The committed neutral tile carrying the streets schema's layers.
const STREETS_TILE_BYTES: &[u8] = include_bytes!("../../../fixtures/mapbox/vendor_style_tile.pbf");
/// The golden the streets-schema fallback pins.
const STREETS_GOLDEN_FILE: &str = "streets_zoom14_light_vector_base.png";

/// The omv-schema fixture tile's address.
const OMV_TILE_KEY: TileKey = TileKey {
    tile_x: 18,
    tile_y: 27,
    zoom_level: 6,
};
/// The committed neutral tile carrying the omv schema's layers.
const OMV_TILE_BYTES: &[u8] = include_bytes!("../../../fixtures/here/vendor_style_tile.mvt");
/// The golden the omv-schema fallback pins.
const OMV_GOLDEN_FILE: &str = "omv_zoom6_light_vector_base.png";

/// The longitude span the web-mercator world covers, in degrees.
const WORLD_LONGITUDE_SPAN_DEGREES: f64 = 360.0;
/// The longitude at the world's western edge, in degrees.
const WORLD_WEST_LONGITUDE_DEGREES: f64 = -180.0;

/// The geographic center of one web-mercator tile address.
fn tile_center(tile_key: TileKey) -> GeographicCoordinate {
    let tile_count = f64::from(1_u32 << tile_key.zoom_level);
    let longitude = (f64::from(tile_key.tile_x) + 0.5) / tile_count * WORLD_LONGITUDE_SPAN_DEGREES
        + WORLD_WEST_LONGITUDE_DEGREES;
    let mercator_y =
        std::f64::consts::PI * (1.0 - 2.0 * (f64::from(tile_key.tile_y) + 0.5) / tile_count);
    GeographicCoordinate {
        latitude: mercator_y.sinh().atan().to_degrees(),
        longitude,
    }
}

/// Serves exactly one committed tile and counts every fetch, so a test proves
/// selecting a fallback document performs none.
struct SchemaFixtureProvider {
    tile_key: TileKey,
    tile_bytes: &'static [u8],
    source_name: &'static str,
    maximum_zoom_level: u8,
    fetch_count: Arc<AtomicUsize>,
}

#[async_trait]
impl VectorTileProvider for SchemaFixtureProvider {
    fn source_descriptor(&self) -> VectorTileSourceDescriptor {
        VectorTileSourceDescriptor {
            source_name: self.source_name.to_string(),
            attribution_text: "Committed neutral schema fixture".to_string(),
            minimum_zoom_level: 0,
            maximum_zoom_level: self.maximum_zoom_level,
            style_hints: Vec::new(),
        }
    }

    async fn fetch_vector_tile(
        &self,
        tile_x: u32,
        tile_y: u32,
        zoom_level: u8,
    ) -> Result<VectorTileData, SDKError> {
        self.fetch_count.fetch_add(1, Ordering::SeqCst);
        if TileKey::new(tile_x, tile_y, zoom_level)? != self.tile_key {
            return Err(SDKError::ResponseParsingFailure(format!(
                "the fixture provider serves no {zoom_level}/{tile_x}/{tile_y}"
            )));
        }
        VectorTileData::from_wire_bytes(tile_x, tile_y, zoom_level, self.tile_bytes.to_vec())
    }
}

/// Builds a provider for one schema fixture and the counter its fetches share.
fn fixture_provider(
    tile_key: TileKey,
    tile_bytes: &'static [u8],
    source_name: &'static str,
    maximum_zoom_level: u8,
) -> (Arc<SchemaFixtureProvider>, Arc<AtomicUsize>) {
    let fetch_count = Arc::new(AtomicUsize::new(0));
    let provider = Arc::new(SchemaFixtureProvider {
        tile_key,
        tile_bytes,
        source_name,
        maximum_zoom_level,
        fetch_count: Arc::clone(&fetch_count),
    });
    (provider, fetch_count)
}

/// Renders the fixture tile through the fallback style and asserts the frame
/// draws and places at least one label before capturing it.
async fn render_fallback_frame(
    style_id: &str,
    provider: Arc<SchemaFixtureProvider>,
    tile_key: TileKey,
) -> Option<CapturedFrame> {
    let mut renderer = request_renderer_or_skip()?;
    let viewport: ViewportPixels = square_viewport();
    let mut scheduler = VectorBaseScheduler::from_style_id(provider, style_id)
        .expect("the committed fallback style loads");
    let camera = MapCamera::new(
        tile_center(tile_key),
        f64::from(tile_key.zoom_level),
        0.0,
        0.0,
    );
    let visible_tile_keys = camera.visible_tile_keys(
        &viewport,
        DEFAULT_FIELD_OF_VIEW_DEGREES,
        tile_key.zoom_level,
    );
    let vector_base_frame = scheduler
        .resolve_frame(&visible_tile_keys, camera.zoom_level)
        .await;
    assert!(
        vector_base_frame.drawn_tile_count > 0,
        "{style_id}: the schema fixture tile must draw"
    );
    let label_layer =
        vector_base_frame.label_layer(&camera, &viewport, DEFAULT_FIELD_OF_VIEW_DEGREES);
    assert!(
        label_layer.as_ref().is_some_and(|layer| !layer.is_empty()),
        "{style_id}: the fallback style must place at least one label"
    );
    if let Some(background) = vector_base_frame.background {
        renderer.set_clear_color_rgba(background);
    }
    let mut pool = TileTexturePool::new(0);
    let base_overlays = vector_base_frame.overlays.materialize_flat_overlays();
    Some(
        renderer
            .render_captured_frame_layers_and_labels(
                &camera,
                &viewport,
                &[],
                &mut pool,
                &base_overlays,
                None,
                label_layer.as_ref(),
            )
            .expect("the fallback base frame renders"),
    )
}

#[tokio::test]
async fn the_streets_fallback_style_draws_its_golden_frame() {
    let (provider, _fetch_count) =
        fixture_provider(STREETS_TILE_KEY, STREETS_TILE_BYTES, "streets/fixture", 22);
    let Some(captured_frame) =
        render_fallback_frame(VECTOR_STYLE_ID_STREETS_LIGHT, provider, STREETS_TILE_KEY).await
    else {
        return;
    };
    compare_or_create_golden(
        &captured_frame,
        STREETS_GOLDEN_FILE,
        "the streets-schema fallback base scene",
        GoldenTolerance::STANDARD,
    );
}

#[tokio::test]
async fn the_omv_fallback_style_draws_its_golden_frame() {
    let (provider, _fetch_count) =
        fixture_provider(OMV_TILE_KEY, OMV_TILE_BYTES, "omv/fixture", 17);
    let Some(captured_frame) =
        render_fallback_frame(VECTOR_STYLE_ID_OMV_LIGHT, provider, OMV_TILE_KEY).await
    else {
        return;
    };
    compare_or_create_golden(
        &captured_frame,
        OMV_GOLDEN_FILE,
        "the omv-schema fallback base scene",
        GoldenTolerance::STANDARD,
    );
}

/// Selecting each fallback style compiles its document without a fetch, so an
/// install never depends on a network or a hosted style resource.
#[test]
fn selecting_each_fallback_style_needs_no_fetch() {
    for (style_id, tile_key, tile_bytes, source_name, maximum_zoom_level) in [
        (
            VECTOR_STYLE_ID_STREETS_LIGHT,
            STREETS_TILE_KEY,
            STREETS_TILE_BYTES,
            "streets/fixture",
            22,
        ),
        (
            VECTOR_STYLE_ID_OMV_LIGHT,
            OMV_TILE_KEY,
            OMV_TILE_BYTES,
            "omv/fixture",
            17,
        ),
    ] {
        let (provider, fetch_count) =
            fixture_provider(tile_key, tile_bytes, source_name, maximum_zoom_level);
        let scheduler = VectorBaseScheduler::from_style_id(provider, style_id)
            .expect("the committed fallback style loads");
        assert_eq!(scheduler.style_id(), style_id);
        assert!(
            scheduler.style().unsupported.is_empty(),
            "{style_id}: the fallback document declares unsupported properties: {:?}",
            scheduler.style().unsupported
        );
        assert_eq!(
            fetch_count.load(Ordering::SeqCst),
            0,
            "{style_id}: selecting the committed fallback fetched a tile"
        );
        assert!(
            scheduler
                .style()
                .sources
                .values()
                .all(|source| match source {
                    rustic_maps_style::CompiledSource::Vector(vector_source) =>
                        vector_source.url.is_none() && vector_source.tiles.is_empty(),
                    _ => true,
                }),
            "{style_id}: the fallback document must be host-bound, naming no fetch address"
        );
    }
}

/// Acquires the renderer or prints why the CPU-only environment skips.
fn request_renderer_or_skip() -> Option<HeadlessTileRenderer> {
    match WgpuGraphicsContextSource.request_graphics_context() {
        Ok(graphics_context) => Some(
            HeadlessTileRenderer::with_graphics_context(graphics_context)
                .expect("the pipeline builds on the acquired context"),
        ),
        Err(error) => {
            println!("skipping GPU golden test: no graphics adapter available ({error})");
            None
        }
    }
}
