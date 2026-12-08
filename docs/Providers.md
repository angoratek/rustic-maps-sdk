# Providers

The SDK draws maps and answers search, routing and traffic calls through a provider
layer built on vendor-neutral contracts. `platform/providers.json` describes every
provider: key, display name, credential shape, platform availability, attribution, terms
and fixture routes. The SDK registers nine provider keys (MapQuest, HERE, Google Maps,
TomTom, Mapbox, Radar, OSRM, Valhalla, Photon) and three tile sources (OpenStreetMap
Standard raster, OpenStreetMap US vector, OpenFreeMap vector). Applications select a
provider per capability, may mix vendors on one map, and never carry a credential in a
build.

## The registry

`platform/providers.json` is the single descriptor source for the reference
applications, development server, test harness and playground. It declares
`schema_version`, `fixture_base_path` (`/providers`),
`reference_app_user_agent_template`, `keyless_base_map` and `providers`.

### What a descriptor declares

The fields a settings surface renders, the dispatch reads and the harness serves:

```json
{
  "provider_key": "mapquest",
  "display_name": "MapQuest",
  "credential_label": "API key",
  "registration_available": {
    "android": true, "ios": true, "react_native": true, "wasm": true
  },
  "attribution_text": "Map data © OpenStreetMap contributors (ODbL) — tile imagery © MapQuest",
  "terms_note": "MapQuest terms apply: rate limits and a 30-day raster-tile caching ceiling.",
  "settings_hint": "Create a key in the MapQuest developer console.",
  "wasm_registration": "mapquest"
}
```

It also declares `served_contracts` and `fixture_routes` (method, path pattern, the
served `contract` the route answers and the committed fixture). A declared contract with
no committed payload is recorded in `fixtureless_contracts` with its `contract` and a
reviewed `reason`, so a live-only source stays explicit instead of silently uncovered.
Optional: `maximum_zoom_level`, `vector_styles`,
`style_resource_hosts`, `url_template`, `glyphs_url_template`, `raster_url_template`,
`vector_style`, `raster_tile_cache_ceiling_days`, `demo_base_url`, `demo_base_url_note`.
No credential value is stored; `platform/reference-scenes.json` carries no descriptor.

### The keyless base map

`keyless_base_map` names the provider key and style id a keyless application paints, for
example `{ "provider_key": "openfreemap", "style_id": "bright-light" }`. The application
registers the credential-less raster descriptor and installs this vector style once the
map view exists; an omitted field keeps the default raster start. The browser demo
starts raster and offers the vector bases one tap away.

### Consumers

The reference applications render one settings row per descriptor and use
`wasm_registration` for browser dispatch. `platform/web/serve.mjs` serves each
`fixture_routes` entry under `/providers/{provider_key}/{provider-relative path}`.
Adding a provider is a provider crate, a descriptor and a registration dispatch arm.

## Credentials

### Runtime entry on every target

A gear control near the readiness chip opens settings: provider credentials,
persistence, map SDK settings, attribution and terms. Each row shows display name,
credential label, a masked secure entry, status, Apply and Clear; a field is never
echoed in full, a confirmation shows at most the last four characters, paste is allowed
and there is no show-key affordance.

- Apply calls `configure_provider_set`, or `set_provider_credential_with_tile_cache`,
  flips the status and retries initialization; a refusal is shown verbatim.
- Clear removes the credential and UI state; there is no unregister operation, so a
  restart is required to become keyless.
- Without a key the application starts providerless, renders cached or recorded imagery,
  reports "Set a provider key to load live map data" and surfaces
  `ProviderNotConfigured` verbatim.
- An unregistered provider renders disabled-with-reason.

| Target | Entry seam | Persistence |
|---|---|---|
| Android (Compose) | `applyProviderCredential(providerKey, credential)` | Keystore AES/GCM private preferences |
| iOS (SwiftUI) | `applyProviderCredential(_:_:)` | Keychain, `kSecClassGenericPassword` |
| React Native | `setProviderCredential(providerKey, credential)` `@ReactMethod` | `getStoredCredential`/`setStoredCredential`/`clearStoredCredential` |
| WebAssembly | settings panel over `configureProvider` | Browser `localStorage`, explicit opt-in only |

The iOS Keychain service is `com.angoratek.rustic-maps.refapp.provider-credentials`;
React Native uses Keychain on iOS and Android Keystore AES/GCM on Android.

### Persistence rules

Session-only is the default. "Remember on this device" (default off) persists to the
secure store, so off means the value is gone at process end; a failed secure store is
reported honestly and falls back to session-only. The browser exception is
`localStorage` on the demo origin, opt-in and warned as readable; native keeps the
secure store, and automation injection is never persisted.

### Automation injection

Android accepts a launch-intent extra `providerApiKey` (`adb shell am start -e
providerApiKey …`, or `ActivityScenario`) through the settings registration path,
together with an explicit `providerKey` that names the provider it belongs to. iOS
applies `PROVIDER_API_KEY` only together with `PROVIDER_KEY`, and React Native
requires the same explicit pair. On every platform a credential without an
explicit provider key is not applied, so a run that supplies only the credential
stays keyless; registry availability never supplies a default. The value is never
persisted, logged or compiled; without it the run is keyless and provider-dependent
cases skip. CI supplies it only to the UI-test job.

```bash
# Android: the intent extras are forwarded from the host environment.
PROVIDER_API_KEY=<credential> PROVIDER_KEY=mapquest \
./gradlew :reference-application:connectedDebugAndroidTest \
  -Pandroid.testInstrumentationRunnerArguments.providerApiKey="$PROVIDER_API_KEY" \
  -Pandroid.testInstrumentationRunnerArguments.providerKey="$PROVIDER_KEY"

# iOS: TEST_RUNNER_ is required, because xcodebuild does not forward the
# shell environment to the UI-test runner; a bare PROVIDER_API_KEY, or a
# credential without TEST_RUNNER_PROVIDER_KEY, leaves the run keyless.
TEST_RUNNER_PROVIDER_API_KEY=<credential> TEST_RUNNER_PROVIDER_KEY=mapquest \
xcodebuild test -project ReferenceApplication.xcodeproj \
  -scheme ReferenceApplication -sdk iphonesimulator \
  -destination 'platform=iOS Simulator,name=iPhone 17 Pro'
```

Keyed captures use the same seams for one session and publish no credential;
`Release.md` records commands and revision.

### No build-time credential exception

Every build is keyless. Credentials enter at runtime, and automation may inject one for
a session without persisting or logging it. The one former exception, a hosted-device
demo carrying a dedicated key, was retired on 2026-11-20
(`PRD.md` §6 item 79): no distributed or hosted artifact may carry a provider credential,
and `CHANGELOG.md` records the change.

### What must never carry a credential

No credential in a build input, source file, fixture, doc page, log, diagnostic, error
detail, crash report, screenshot or the shared demo artifact; no build field, plist key,
`local.properties` line or `.xcconfig` carries one. GitHub Release, npm/Maven/SwiftPM
package, docs download, repository, fixture and screenshot stay keyless and
runtime-entered.

### Browser transport

Transport is `reqwest`/`tokio` natively and `window.fetch` on WebAssembly; key
injection, retries, pacing, timeouts and status mapping live in the shared client.

```rust
pub trait HttpTransport: Send + Sync {
    async fn execute(&self, request: HttpRequest) -> Result<HttpResponse, TransportError>;
}
```

`HttpRequest`/`HttpResponse` are byte and header records. The browser drops the
Fetch-forbidden names (`user-agent`, `cookie`, `host`, `origin`, `referer`,
`connection`) and cannot set `content-length`, `accept-encoding`, `proxy-*` or `sec-*`;
native still sends the declared user agent. A browser-entered key is visible to the page
and network panel; CORS and that exposure are inherent. The goal is to avoid shipping a
key by default, not to promise secrecy from the page's own user.

`scripts/smoke-providers.mjs` exercises every registry provider's served contracts in a
browser and `scripts/live-style-smoke.mjs` fetches a live style, sprite pair, glyph
range and tile; both read keys from `~/.everymap/config.toml` (provider smoke), never
print or write them, and never run in CI.

## Coverage matrix

Cell entries name the everymap type the SDK's bridge wraps; a dash means no registration
path, and registration is refused rather than stubbed.

| Provider | Key | Geocoding | Search and type-ahead | Routing | Matrix | Traffic | Raster tiles | Vector tiles | Credential |
|---|---|---|---|---|---|---|---|---|---|
| MapQuest | `mapquest` | `MapQuestGeocoder` | `MapQuestPlaceSearchProvider`, `MapQuestAutocompleteProvider` | `MapQuestRouter` | `MapQuestDistanceMatrix` | `MapQuestTrafficProvider` | `MapQuestRasterTileProvider` | — | API key, query parameter `key` |
| Photon | `photon` | `PhotonGeocoder` | `PhotonPlaceSearchProvider`, `PhotonAutocompleteProvider` | — | — | — | — | — | None, or a deployment URL |
| OSRM | `osrm` | — | — | `OsrmRouter` | — | — | — | — | None, or a deployment URL |
| Valhalla | `valhalla` | — | — | `ValhallaRouter` | — | — | — | — | None, or a deployment URL |
| HERE | `here` | `HereGeocoder` | — | `HereRouter` | — | `HereTraffic` | — | `HereTileProvider` | API key, query parameter `apiKey` |
| Google Maps | `google` | `GoogleGeocoder` | — | `GoogleRouter` | — | — | — | — | API key, query parameter `key` |
| TomTom | `tomtom` | `TomTomGeocoder` | — | `TomTomRouter` | — | `TomTomTraffic` | `TomTomTileProvider` | — | API key, query parameter `key` |
| Mapbox | `mapbox` | `MapBoxGeocoder` | — | `MapBoxRouter` | — | — | — | `MapBoxTileProvider` | Access token, query parameter `access_token` |
| Radar | `radar` | `RadarGeocoder` | — | `RadarRouter` | — | — | — | — | API key, `Authorization` header |
| OpenStreetMap Standard | `openstreetmap` | — | — | — | — | — | `UrlTemplateRasterTileProvider` | — | None |
| OpenStreetMap US | `osmus` | — | — | — | — | — | — | `UrlTemplateVectorTileProvider` | None |
| OpenFreeMap | `openfreemap` | — | — | — | — | — | — | `UrlTemplateVectorTileProvider` | None |

The three tile sources are base-map sources in the layers control, not capability-picker
rows, and serve no callable contract besides tiles.

### Credential shapes

One string in the credential slot:

| Shape | Providers | Value |
|---|---|---|
| Query-parameter key | MapQuest, HERE, Google Maps, TomTom, Mapbox | The issued API key; the provider crate names its parameter |
| Header key | Radar | The issued API key, sent as `Authorization` |
| Deployment address | OSRM, Valhalla | The deployment base URL; an empty value reaches the crate's local default, so a shared deployment must be named |
| Deployment address or public instance | Photon | The deployment base URL; an empty value reaches the public Photon instance |
| None | OpenStreetMap Standard, OpenStreetMap US, OpenFreeMap | Empty |

Defaults: `http://localhost:5000` (OSRM), `http://localhost:8002` (Valhalla),
`https://photon.komoot.io` (Photon). `demo_base_url` and `demo_base_url_note` name a
public server for keyless providers so a shared deployment is always named;
`credential_label` controls the field, and a blank label means keyless.

### Availability, attribution and terms

`registration_available`, `attribution_text` and `terms_note` come from the descriptor.
OpenStreetMap Standard is unavailable on WebAssembly; OpenStreetMap US and OpenFreeMap
are native-only. The HERE notice `© 20XX HERE, XXX` substitutes year and licensee and
must be refreshed within 24 hours.

### Registration model

- `configure_provider(contract, provider_key, credential)` fills one capability, leaving
  every other slot serving.
- `configure_provider_set(provider_key, credential)` fills every capability the catalog
  row serves.
- `set_provider_credential` is removed, because a catalog with several credentialed
  providers cannot infer the set; `set_provider_credential_with_tile_cache` remains.
- A provider that does not serve the contract is refused before any slot changes with
  `ProviderNotConfigured` on native and `unsupportedCapability` in the browser. An empty
  credential is legal only for a keyless provider.

### Per-capability selection

The registry holds one slot per contract; `configure_provider` replaces one, so a map
can mix a geocoding vendor, a URL-template tile source and another router. A refused key
leaves the previous provider and throws. `provider_registrations()` reports each
capability in stable order with serving key, display name and installation state:
Geocoding, Routing, Distance matrix, Place search, Traffic incidents, Traffic flow,
Elevation, Raster tiles, Vector tiles, Offline routing. Unconfigured reads "Not
configured"; a picker offers only descriptors declaring the capability for the platform,
and the choice joins the versioned preferences record. Eight contract families accept a
host implementation through the UDL `[Trait, WithForeign]` interface and
`register_*_from_foreign`, which writes the same slot, last write wins. Vector tiles and
offline routing keep dedicated calls.

### What makes a provider selectable

1. The crate is a workspace dependency of `rustic-maps-native-core` and
   `rustic-maps-web-bindings`.
2. The native catalog row has key, display name, credential requirement, served
   contracts, install and install-all calls, and tile ceilings.
3. The wasm dispatch row has the same key and display name.
4. `platform/providers.json` has a descriptor with display name, credential label,
   per-platform availability, attribution, terms, settings hint, `wasm_registration` and
   fixture routes.
5. The iOS resource mirror is refreshed and the platform-parity gate passes.
6. Android and web dispatch read the descriptor; iOS and React Native carry a
   registration arm per credentialed provider.
7. The provider-name guard passes.
8. The provider-capability pages, the add-a-provider guide and the Rust page describe
   it.

The catalog table is the only other place a provider name reaches the binding; compiling
a crate does not make it selectable.

### The provider layer behind the SDK

- **`everymap-core`** owns contracts and portable plumbing: transport seam, pacing,
  retry, timeouts, request observation and sixteen contract traits.
- **`everymap-providers-*`** owns vendor URLs, credentials, status mapping, attribution
  and terms; eleven crates are published.
- **`rustic-maps-core::everymap_bridge`** adapts eight families: geocoding, place search
  with type-ahead, routing, distance matrix, traffic incidents and flow, raster tiles
  and vector tiles.
- **`geospatial-traits`** is the in-repo contract for host implementations and UDL
  callbacks.

## Provider-backed tile sources

A provider-backed tile source joins the map through one tile path. The provider crate
implements the SDK's existing tile contract; the shared provider table, the native
catalog and the registry descriptor describe the provider as data; the renderer's
existing scheduler consumes the registered slot. A new provider adds no second fetch,
decode, cache or draw path, and no second set of contracts.

### The one tile path

Six layers carry one tile source, each with one responsibility:

| Layer | Owns | Lives in |
|---|---|---|
| Provider contract | the request and the response, and the vector tileset's metadata | the provider crate |
| Bridge | record and error conversion only; no vendor knowledge | `rustic_maps_core::everymap_bridge` |
| Shared table | key, display name, credential requirement, served contracts | `rustic_maps_providers::PROVIDER_ENTRIES` |
| Native catalog | construction dispatch and raster cache terms | `rustic_maps_native_core::provider_catalog::PROVIDER_CATALOG` |
| Registry descriptor | settings and layers facts, fixture routes, style families | `platform/providers.json` |
| Scheduler | fetch, decode and draw | `rustic_maps_rendering` |

Both tile contracts register into one `ProviderRegistry` slot per capability:
`MapSdk::register_raster_tile_provider` fills the raster slot and
`MapSdk::register_vector_tile_provider` fills the vector slot. The renderer reads the
registered handle; the provider key names the cache namespace and the selection record,
never a draw path. On WebAssembly the same handle is mirrored into the canvas'
`SHARED_RASTER_TILE_PROVIDER` and `SHARED_VECTOR_TILE_PROVIDER` slots, so the generated
`MapSdk` and the hand-written canvas draw through one provider.

### The vector descriptor

`VectorTileProvider` has two members: a synchronous
`source_descriptor() -> VectorTileSourceDescriptor` and an asynchronous
`fetch_vector_tile(tile_x, tile_y, zoom_level) -> VectorTileData`.

The provider layer's descriptor,
`everymap_core::domains::tiling::VectorTileSourceDescriptor`, carries:

| Field | Type | Meaning |
|---|---|---|
| `source_name` | `String` | the tileset's cache namespace and status label |
| `attribution_text` | `String` | the line the tileset's terms require |
| `minimum_zoom_level` | `u8` | lowest served zoom |
| `maximum_zoom_level` | `u8` | highest served zoom |
| `tile_encoding` | `VectorTileEncoding` | the wire encoding before transport decompression |
| `style_hints` | `Vec<String>` | the schema or style family the tileset is designed for |

The SDK's contract, `geospatial_traits::VectorTileSourceDescriptor`, carries the same
fields except `tile_encoding`: every fetched `VectorTileData` reports the encoding its
own payload arrived in, so the decoder unwraps per tile. The UDL mirror used by a
foreign provider carries all six fields, and the bridge drops `tile_encoding` when it
adapts the provider to the SDK contract.

HERE's `HereTileProvider` is the reference shape: `source_name: "here/vector"`,
`attribution_text: HERE_VECTOR_ATTRIBUTION`, `minimum_zoom_level: 0`,
`maximum_zoom_level: HERE_VECTOR_MAXIMUM_ZOOM_LEVEL` (17),
`tile_encoding: MapboxVectorTile`, `style_hints: ["omv", "base"]`. Its fetch is
`GET {base}/vectortiles/{layer}/mc/{z}/{x}/{y}/omv` with layer `base`.

### The raster path

`RasterTileProvider` has one member:
`fetch_raster_tile(request: &RasterTileRequest) -> RasterTileData`. The request carries
`tile_x`, `tile_y`, `zoom_level`, `image_format` and `tile_resolution`; the response
echoes the format and resolution and carries the encoded bytes.

There is no `RasterTileSourceDescriptor` in `geospatial-traits` or `everymap-core`
today, and the raster contract has no metadata member. A catalog raster provider
therefore takes its attribution and cache terms from data: the registry descriptor's
`attribution_text` and `raster_tile_cache_ceiling_days`, and the catalog row's
`raster_tile_cache_ceiling_seconds` and `raster_tile_maximum_zoom_level`. The
registry's single `maximum_zoom_level` is a vector-first field (see the zoom gap
below). This is the one asymmetry between the two tile contracts. The design keeps it: adding a
`source_descriptor()` to `RasterTileProvider` would change an interface every foreign
implementor compiles against, so it is not an addition-only change.

### A provider-backed vector source, end to end

The HERE vector source shows every seam a second provider repeats.

1. **Provider crate.** `HereTileProvider` implements
   `everymap_core::domains::tiling::VectorTileProvider` and returns the descriptor
   above. The vendor URL, credential parameter, status mapping and attribution stay in
   `everymap-providers-here`; no SDK crate imports it.
2. **Shared table.** The `PROVIDER_ENTRIES` row for `here` declares
   `provider_key: "here"`, `display_name: "HERE"`, `credential_required: true` and
   `served_contracts` including `Contract::VectorTiles`.
3. **Registry descriptor.** The `platform/providers.json` descriptor declares the same
   key and display name, `credential_label: "API key"`, `registration_available` for
   each target, `attribution_text`, `terms_note`, `settings_hint`,
   `wasm_registration: "here"`, `served_contracts` including `vector_tiles`,
   `maximum_zoom_level: 17`, `vector_styles` (style id `omv-light` and the published
   document address), `style_resource_hosts` and the vector-tile, style-document,
   glyph and sprite `fixture_routes`.
4. **Dispatch arm.** The `PROVIDER_CATALOG` row names `install: install_here_contract`.
   That calls `install_shared_vendor(map_sdk, contract, "here", credential)`, which
   calls `rustic_maps_providers::build_vendor("here", …)`. `build_vendor` selects
   `here_implementations`, which returns `VendorImplementations` with
   `vector_tiles: Some(Arc::new(HereTileProvider…))`, the authenticated
   `style_resources` fetch and `style_resource_hosts: HERE_STYLE_RESOURCE_HOSTS`.
   `install_vendor_contract`'s `ProviderContract::VectorTiles` arm wraps the provider in
   `EveryMapVectorTileProvider`, calls `MapSdk::register_vector_tile_provider`, and
   registers the style-resource fetch through `register_vector_tile_style_resources`.
   A key the build does not carry, or a contract the provider does not serve, returns
   `ProviderNotConfigured` before any slot changes.
5. **SDK consumption.** An application calls
   `MapSdk::configure_provider(ProviderContract::VectorTiles, "here", credential)` or
   `configure_provider_set("here", credential)`. It paints the base with
   `MapView::set_provider_vector_tile_source_from_document(ProviderVectorTileSource {
   provider_key: "here", style_id: "omv-light" }, document_url)`, because the hosted
   document matches the OMV tileset the provider serves. The committed `omv-light`
   fallback installs the same schema through the committed-style member when the hosted
   resource is refused. The view checks the
   selected provider key, takes `required_vector_tile_provider()`, reads
   `source_descriptor()`, fetches the document through
   `style_resource_client(provider_key)` (the provider client applies the credential
   and the host scope), builds
   `VectorBaseScheduler::from_style_document_json(provider, style_id, document)`,
   prefetches the document's glyphs and sprites, and installs the scheduler. The
   committed-style member, `set_provider_vector_tile_source`, is the same path with
   `VectorBaseScheduler::from_style_id`. Neither member fetches a tile; the scheduler
   does.

Application code can also serve vector tiles with no provider crate by implementing the
foreign `VectorTileProvider` callback (the synchronous `source_descriptor()` and the
asynchronous `fetch_vector_tile`) and registering through
`MapSdk::register_vector_tile_provider_from_foreign`. The selection is recorded under
the application key `application`, and `vector_tile_provider_is_registered()` reports
the slot. The browser has no foreign-callback seam; a page configures a provider or
registers a URL-template source.

The URL-template record carries terms text, `{s}` subdomains, per-request headers and
style hints; null or empty fields declare none and every value is handed to the provider
layer. The browser consults no named declaration, so extras are caller-declared; native
inherits a matching keyless tileset's recorded extras.

### A provider-backed raster source, end to end

HERE's Raster Tile API addresses one tile as `{z}/{x}/{y}/{size}/{format}` under its
raster base. The provider crate owns the base URL, as it owns every vendor address. A
`HereRasterTileProvider` maps the contract request:

| `RasterTileRequest` field | HERE path segment |
|---|---|
| `zoom_level` | `{z}` |
| `tile_x` | `{x}` |
| `tile_y` | `{y}` |
| `RasterTileResolution::Standard` | `256` |
| `RasterTileResolution::Retina` | `512` |
| `RasterImageFormat::Png` | `png` |
| `RasterImageFormat::Jpeg` | `jpeg` |

The credential is the parameter HERE already uses: `HERE_CREDENTIAL_PARAMETER` is
`"apiKey"`, and `HereClient::build_request` applies it to every request. The provider
echoes the request through `RasterTileData::for_request`, so the format and resolution
the renderer asked for are the format and resolution it receives.

The addition has four data seams and no renderer change:

1. **Provider crate.** A `HereRasterTileProvider` implements
   `everymap_core::domains::tiling::RasterTileProvider`, is exported from
   `everymap-providers-here`, and adds `ServedContract::RasterTiles` to the crate's
   `PROVIDER_DESCRIPTOR`.
2. **Shared table.** `Contract::RasterTiles` joins HERE's `served_contracts`. The
   `Contract` enum already has the variant; only the row changes.
3. **Catalog row.** The existing HERE `ProviderCatalogEntry` becomes:

   | Field | HERE value |
   |---|---|
   | `provider_key`, `display_name`, `credential_required` | read from `shared_provider_entry("here")` |
   | `served_contracts` | `native_contracts::<…>(shared_provider_entry("here").served_contracts)`, now including `Contract::RasterTiles` |
   | `install` | `install_here_contract` |
   | `raster_tile_cache_ceiling_seconds` | `Some(HERE_RASTER_TILE_CACHE_CEILING_SECONDS)` |
   | `raster_tile_maximum_zoom_level` | `Some(HERE_RASTER_TILE_MAXIMUM_ZOOM_LEVEL)` |

   `here_implementations` also sets
   `raster_tiles: Some(Arc::new(HereRasterTileProvider…))`. The existing
   `install_vendor_contract` `ProviderContract::RasterTiles` arm wraps it in
   `EveryMapRasterTileProvider` and calls `MapSdk::register_raster_tile_provider`.
   The row's key, display name, credential requirement and served-contract list stay
   derived from the shared table.
4. **Registry descriptor.** The HERE descriptor adds `raster_tiles` to
   `served_contracts`, `raster_tile_cache_ceiling_days`, a
   `raster_maximum_zoom_level` field (see the zoom gap below) and a `raster_tiles`
   `fixture_routes` entry with a committed PNG.

The renderer needs nothing new. `MapView` attaches with
`required_raster_tile_provider()` and builds its scheduler through
`new_raster_tile_scheduler` →
`TileScheduler::new(tile_provider, texture_pool, requested_image_format,
requested_tile_resolution, maximum_fetches_per_frame)`; a registration change replaces
that scheduler. On WebAssembly the canvas reads the mirrored slot through
`registered_raster_tile_provider()`. A registered provider wins over a page's live
URL-template fallback, and `set_provider_credential_with_tile_cache` accepts HERE once
the catalog row serves `RasterTiles` and declares a ceiling: it wraps the uncached
provider in `CachedRasterTileProvider` under the HERE key's namespace.

MapQuest and TomTom already register into the same raster slot. OpenStreetMap Standard
is a live-only base map: its tiles are served by `tile.openstreetmap.org` under the
OpenStreetMap tile usage policy, and the registry commits no tile for it. Its descriptor
records `raster_tiles` in `fixtureless_contracts` with that reason. No test serves
another provider's recorded tile under its key: the browser fallback case answers the
intercepted live host with a generated placeholder image.

### Code gaps this design records

- **No HERE raster provider in the pinned provider layer.**
  `everymap-providers-here` 0.5.0 exports `HereTileProvider` (vector) and no raster
  tile provider, and its `PROVIDER_DESCRIPTOR.contracts` lists `VectorTiles` and
  `Imaging` but not `RasterTiles`. The addition named above is a
  `HereRasterTileProvider`. Until it ships, the registry must not declare
  `raster_tiles` for HERE: a declared contract with no construction arm would advertise
  a capability the build refuses.
- **No raster source descriptor.** The raster contract supplies bytes only, so a
  provider-owned raster attribution and zoom span do not exist as a type. They stay in
  the registry descriptor and the catalog row. A new `RasterTileSourceDescriptor` is the
  additive shape if that changes; a new required method on `RasterTileProvider` is not
  addition-only for existing foreign implementors.
- **One zoom field for two tilesets.** A registry descriptor carries one
  `maximum_zoom_level`, while HERE vector is 17 and HERE raster may declare another.
  The catalog already separates `raster_tile_maximum_zoom_level`, but the registry does
  not. The additive fix is a `raster_maximum_zoom_level` descriptor field read into the
  existing catalog `raster_tile_maximum_zoom_level`.
- **No HERE raster fixture.** The vector fixtures are neutral authored tiles. A raster
  addition needs one committed PNG under the provider's key and a `fixture_routes`
  entry; a neutral authored PNG proves the URL, the credential placement and the
  decode without redistributing vendor imagery. One tile is not a demo tile set, so the
  base row stays credential-gated (see the rows below).
- **No vector-tile display name in the capability map.** The settings surface's
  capability-title map carries `raster_tiles` but not `vector_tiles`; a descriptor that
  declares `vector_tiles` and reaches the capability list would title its row with the
  raw contract key. The reference surface treats vector tiles as a base-map family, so
  an addition that exposes it as a capability row adds the display name.

### Contract and binding additions

A catalog provider addition needs no new contract member. The frozen UDL already
carries the complete surface both tile paths use:

| Surface | Members the addition uses | Change |
|---|---|---|
| Frozen UDL (`rustic_maps.udl`) | `RasterTileProvider`, `register_raster_tile_provider_from_foreign`, `VectorTileProvider`, `VectorTileSourceDescriptor`, `ProviderVectorTileSource`, `configure_provider`, `configure_provider_set`, `set_provider_credential_with_tile_cache`, `set_provider_vector_tile_source`, `set_provider_vector_tile_source_from_document` | none |
| WebAssembly contract (`rustic_maps_wasm.udl`) | the same members minus the native `MapView` interface; `MapSdk.configure_provider` is exported | none; the split test keeps the two files in step |
| Kotlin | generated from the UDL | none |
| Swift | generated from the UDL | none |
| React Native | generated by ubrn from the UDL | none |
| WebAssembly TypeScript | `wasm2` generates `MapSdk`; the hand-written canvas declarations cover the canvas only | none; the canvas reads the same shared provider slots |

The additions are addition-only because the capability is data, not a method. A provider
joins by adding `Contract::RasterTiles` or `Contract::VectorTiles` to a row, and every
target reads the same `MapSdk` member that already exists. No signature changes, so no
existing binding or reference application is forced to recompile against a changed
surface.

If a future addition needs a new record, it takes an additive shape: a new dictionary, a
new optional field with a default, or a new `MapSdk` member. A new dictionary outside
`MapView` is copied into `rustic_maps_wasm.udl` in the same change, and the
`contract_sync` test fails if the split drifts. Kotlin, Swift, React Native and the
`wasm2` package are generated build artifacts, so they pick the addition up on the next
build; the browser canvas declarations change only when the canvas itself gains a
member.

Two additions would be wrong for this path. A `MapView.set_provider_raster_tile_source`
member would be native-only, because the wasm contract strips `MapView`, and it would
need a hand-written canvas counterpart for a registration `configure_provider` already
performs. A `ProviderRasterTileSource` record would be unused for the same reason. The
raster slot is contract-keyed, so registering the provider is the selection.

Why the vector member is a dictionary and not a method per provider: the page chooses a
provider key and a style id, both strings, and the provider supplies the rest through
its descriptor. A new vendor adds a row, not a member.

### The invariant

Vendor knowledge stops at the provider crate and the registry descriptor:

- **The provider crate owns** the vendor base URL, the credential parameter
  (`HERE_CREDENTIAL_PARAMETER`), the request path and query, status and error mapping,
  the vector descriptor, transport, pacing, retry and the tileset's attribution and
  terms.
- **The shared table owns** the key, display name, credential requirement and served
  contracts.
- **The native catalog owns** construction dispatch and raster cache terms.
- **The registry descriptor owns** the settings and layers facts: display name,
  credential label, per-platform availability, attribution, terms, hint,
  `wasm_registration`, served contracts, fixture routes, style families, zoom ceiling
  and cache ceiling.
- **The SDK core and renderer may not** name a vendor, build a vendor URL, read a
  credential parameter, map a vendor status or choose a vendor attribution.
  `everymap_bridge` converts records and errors only; the renderer fetches through
  `RasterTileProvider` or `VectorTileProvider`. The SDK does not read
  `platform/providers.json`: that descriptor is a build-time artifact for the reference
  applications, the dev server and the test suites, while the SDK's compiled catalog
  carries the construction row.

The standing question is the one every layer answers the same way: would this work
unchanged for a second provider? If the answer needs a vendor name or URL, the piece
belongs in the provider crate or the descriptor. The provider-name guard enforces the
boundary over the web sources, the wasm sources, the shipped Android wrapper and the
three native reference application shells.

### What a provider addition proves

Every addition carries the same proof set:

1. **Provider crate tests.** The vendor's URL shape, credential parameter, response
   parsing and descriptor fields, with the vendor's own recorded payloads.
2. **Registry parity.** The `registry_parity` test compares every shared-table row
   against its registry descriptor: key, display name, served contracts, credential
   label and `wasm_registration`. A provider in one and not the other fails.
3. **Committed fixtures under the provider key.** Each route in `fixture_routes` maps a
   method and path pattern to a committed payload. The dev server serves it under
   `/providers/{provider_key}/…`, and a native integration test points the vendor
   client at a loopback server carrying the same bytes through `with_base_url`. A
   served contract with no committed payload is declared in `fixtureless_contracts`
   with the reason, as the live-only OpenStreetMap Standard raster base is.
4. **Native bridge tests.** The vendor-provider integration suite drives an exported
   payload through the vendor provider and the bridge, so conversion and error mapping
   are covered where this repository owns them.
5. **Browser cases.** The live-provider, provider-vector-source and live-raster-fallback
   cases register the descriptor against same-origin fixtures and assert the parse and
   the slot; the network guard aborts any request leaving the suite's origin.
6. **Always-on gates.** The contract-sync, platform-parity and UX-parity checks and the
   provider-name guard run under Playwright's global setup and under `node --test`.

The reference application shows the result as rows, never as a vendor name alone:

- A catalog raster descriptor shows a **Raster tiles** capability row and a **Base map**
  row. The picker entries compose `{display_name} · {state}`: `HERE · Needs API key`
  before a credential, `HERE · Ready` after one. With no provider registered the row
  reads "Not configured". A descriptor whose `fixture_routes` carry
  `fixture_kind: "tile_directory"` serves keylessly from committed imagery; a single
  recorded tile does not, so the HERE raster row stays credential-gated.
- A catalog vector descriptor appears in the layers control as a **base-map family**.
  HERE's `omv-light` family appears with its document address, and selecting it calls
  the document member. Its `served_contracts` also makes it visible to the capability
  list, where the missing `vector_tiles` title recorded above falls back to the raw
  contract key. The three keyless URL-template sources are base-map rows and are absent
  from the capability list because they publish no registration alias.
- A capability no descriptor declares on the platform gets no row, so the surface never
  promises a source before a provider carries it. The honest gap is stated in the rows
  that exist: "Not configured" while no provider serves the capability, and
  `{display_name} · Needs {credential_label}` once the descriptor declares it but the
  session holds no credential. Before the provider crate ships, the registry declares no
  `raster_tiles` for HERE, so no HERE entry appears in the Raster tiles row and the HERE
  base row does not appear.

### Layers control and style families

A provider with `raster_tiles` becomes a raster base and one with `vector_tiles` a
vector base; the row states the credential state and attribution. A vendor family
installs through the document member once its credential is applied.

| Key | Base | Style family | Style ids | Style document | Committed fallback | Max zoom |
|---|---|---|---|---|---|---|
| `openstreetmap` | Raster | — | — | `https://tile.openstreetmap.org/{z}/{x}/{y}.png` | — | 19 |
| `osmus` | Vector | `carto` | `carto-light`, `carto-dark` | Committed | — | 15 |
| `openfreemap` | Vector | `openmaptiles` | `bright-light`, `fiord-dark`, `positron-light` | Committed | — | 14 |
| `here` | Vector | `omv` | `omv-light` (HERE Base) | `https://assets.vector.hereapi.com/styles/berlin/base/mapbox/tilezen` | `omv-light` | 17 |
| `mapbox` | Vector | `streets` | `streets-light` (Mapbox Streets) | `https://api.mapbox.com/styles/v1/mapbox/streets-v11` | `streets-light` | 22 |

A style entry that carries a `document_url` may also carry a `committed_style_id`. The
field names the document this project authors for the same schema; it is compiled into
the SDK, so an application installs it through the committed-style member with no fetch
when the provider's hosted resource is refused.

The keyless URL-template providers keep the committed OpenMapTiles and Carto documents:
Bright, Fiord, Positron and Carto, with style ids `bright-light`, `fiord-dark`,
`positron-light`, `carto-light` and `carto-dark`.

## Style documents and assets

### Loading the provider's own style document

The committed cartographic styles target the OpenMapTiles and Carto schemas, and the
committed fallbacks add the Streets and OMV schemas. A provider whose terms permit a
hosted document still serves its own style through the provider's authenticated
style-resource client, registered beside the provider
(`VendorImplementations.style_resources`).
`rustic_maps_core::StyleResourceClient::fetch_style_resource(url)` is the SDK-side
contract; the vendor client applies its authentication provider, transport, token
bucket, retry policy, timeout and request observer, with credential query values
redacted from the observed URL. A `document_url` must be `https` and carry no query,
because the client appends the credential.

A compiled document is kept per provider key and address for the session, so a repeated
install costs no request; a malformed document is never remembered. A missing provider,
missing style-resource fetch, failed request or uncompilable document throws and leaves
the installed base in force.

### Glyphs

The install resolves the document's `glyphs` template and fetches the Latin blocks
through the same client: 256-codepoint blocks `0-255` and `256-511`, committed under
`fixtures/glyphs/`. The pair decodes into one `LabelFont`, cached per provider, document
address and font stack.

### Sprites

The synchronous `SpriteSource` means the install prefetches the style's `sprite` base at
`<base>.json` and `<base>.png`, decodes the atlas and injects it through
`with_prefetched_sprite_atlas`; the atlas is cached per provider, document and base
address. The parser keeps `default` and records a density-specific `@2x` address as
unsupported. The PNG decoder builds on wasm, so the browser decodes the sheet and packs
glyph ranges into a label font, cached per provider, document and resource; a relative
document address is made absolute against the page origin once.

### Host scoping

The credential's scope is the document's own origin plus every declared host:
`VendorImplementations::style_resource_hosts`, mirrored as `style_resource_hosts` in
`platform/providers.json` and carried with the client. Any other host refuses the
install before a request and names the host; a relative reference resolves against the
document directory or its origin when root-relative. A vendor URI scheme is rewritten by
its provider, then held to the same origin-and-declared-host check.

### Vendor URI schemes

The official Mapbox documents name resources with the vendor's URI scheme, which the
provider layer maps:

- `resolve_declared_style_resource_address`, the `StyleResourceClient` rewrite seam,
  returns `None` by default, leaving HERE's addresses to their own rule.
- `mapbox://sprites/{username}/{style_id}` maps to
  `https://api.mapbox.com/styles/v1/{username}/{style_id}/sprite`; a trailing version or
  cache segment is dropped from the Styles API path.
- `mapbox://fonts/{username}/{fontstack}/{range}` maps to
  `https://api.mapbox.com/fonts/v1/{username}/{fontstack}/{range}.pbf`, keeping
  `{fontstack}` and `{range}` for the renderer.

HERE appends `apiKey` and Mapbox appends `access_token` in the provider client.

### Fallbacks and degradation

A glyph or sprite failure degrades labels or icons, never the base:

- An address that cannot become a fetchable `http` or `https` template (a missing
  placeholder, an unrecognized scheme, a reference climbing above the document
  directory) is not a credential risk and is not refused; the install uses the embedded
  Latin range.
- A style with no endpoint or symbol font stack, or an unfetchable, undecodable or
  unpackable range, degrades the same way.
- A style without a sprite, or an unfetchable index or sheet, draws text without icons.
- Where terms refuse hosted resources, the provider keeps a committed style document in
  that schema.

### Committed per-schema fallbacks

A style entry may name a `committed_style_id` beside its hosted `document_url`. That id
is a document this project authors for the same schema, compiled into the SDK: the
streets schema (`streets-light`) and the omv schema (`omv-light`). A provider entry names
one when its terms may refuse a hosted style resource or when an application chooses not
to fetch one.

The committed document is host-bound: its source declares no fetch address, so
installing it through `MapView::set_provider_vector_tile_source` parses it locally and
fetches no style resource. Its text draws through the SDK's embedded Latin range; without
a sprite it draws labels and no icons. The streets document paints background, land use,
water, waterway, aeroway, administrative boundaries, buildings, roads by class with
casing, rail, road names, route shields, place labels and POI labels from the schema's
`landuse`, `landuse_overlay`, `water`, `waterway`, `aeroway`, `admin`, `building`,
`road`, `place_label` and `poi_label` layers. The omv document paints background, earth,
land use, water, boundaries, buildings, roads by `kind` and `kind_detail` with casing,
rail, ferries, paths, road names, route shields, place labels and POI labels from the
schema's `earth`, `landuse`, `water`, `boundaries`, `building`, `roads`, `places` and
`pois` layers.

The goldens `streets_zoom14_light_vector_base.png` and
`omv_zoom6_light_vector_base.png` pin one frame per schema, and a selection test proves
each document installs without a fetch.

### Style and tileset must agree

A style written for one schema paints fragments when served another schema's tiles: each
layer reads a source layer the tile lacks. `vector_style_source_layer_mismatches(tile,
style)` names each painted layer whose `source-layer` is missing and lists the layers
the tile carries; the vector-base install reports the mismatches through the status
readback or the diagnostics ring.

The Mapbox fixture pair (`fixtures/mapbox/vendor_style_document.json`,
`fixtures/mapbox/vendor_style_tile.pbf`) is a neutral document and tile with the Streets
schema's `road`, `water`, `place_label` and `poi_label` layers. The HERE pair
(`fixtures/here/vendor_style_document.json`, `fixtures/here/vendor_style_tile.mvt`)
carries the OMV schema's `water`, `roads` and `places` layers, and its place layer
carries names and POI icons. Both keep resources document-relative for the same-origin
fixture server; the `mapbox://` mapping is exercised by the provider and hosted-resource
tests and the live smoke.

### Terms and vendored assets

- **HERE.** A credential serves Vector Tile API v2 and its referenced assets. Caching is
  bounded by the caching headers, otherwise up to 30 days (24 hours recommended);
  building an asset repository or scaling one request across users is forbidden. Style
  documents, glyphs and sprites are HERE Materials: runtime fetch and on-device cache
  with the developer's credential are allowed, but shipping any in the repository, a
  package or a committed fixture is not.
- **Mapbox.** The Styles API serves style JSON, sprites and glyphs, all Licensed Map
  Content. Terms permit 30-day single-device caching populated directly from the API,
  with no distribution or proxying. Mobile access must use Mapbox Mobile SDKs and Studio
  styles may only run on a Mapbox Map, so the runtime path is web-first; mobile needs an
  Order. No Mapbox asset may be bundled.
- **Tests.** A committed vendor style document is redistribution, so the fixture is
  synthetic with the vendor's structure and neutral content; the live smoke exercises
  the live path.

### What a published style declares

The compiler applies the layout and paint properties a real document uses. Symbol
layout: `text-padding`, `text-pitch-alignment` (`auto` resolves to viewport for a
point-placed label and map for a line-placed one), `icon-text-fit` and
`icon-text-fit-padding`; symbol paint: `icon-opacity`; line paint: `line-translate` and
`line-translate-anchor`. `circle-pitch-alignment` and `circle-pitch-scale` were already
carried.

Every other unimplemented property keeps a named diagnostic in
`CompiledStyle::unsupported`; `fill-pattern` is the one deliberate degradation, drawing
its colour. A known unpaintable kind (`heatmap`, `fill-extrusion`, `hillshade`,
`color-relief`) compiles to `CompiledLayerKind::Other` with one named diagnostic per
layer. The canvas surfaces the list in diagnostics.

### Source binding and attribution

Every committed document declares one vector source keyed `base`. The
`StyleSourceBindings`/`VectorSourceBinding` policy carries zoom clamping, bounds, scheme
and the attribution rule: the style's `minzoom`, `maxzoom` and `attribution` reach the
base, and the provider descriptor fills the rest. The reference application passes the
registry's style attribution into its URL-template source because committed styles
declare none. No tile URL placeholder mapping is needed: the provider owns its URL, and
a style's `tiles`/`url` stays documentation.

## Caching

### Namespacing

Every tile cache is namespaced by the provider that produced its bytes, for raster
tiles, vector payloads and tile packs. One normalized `tile_source_namespace` runs
through the raster request descriptor, cached raster wrapper, pack membership and
installation:

- Catalog provider: the catalog `provider_key`.
- URL-template source: source name plus a hash of its URL template.
- Application provider: an application-supplied stable key, never a shared literal.

One namespaced cache file replaces one file per provider, plus a visible namespace
column on tile packs. The cached raster and vector wrappers share one handle type
(store, namespace, time to live, executor), so a cached provider cannot be built without
a namespace.

### Key rules

Nothing goes into a key that can leak: no credential value, no raw URL. Two credentials
on one provider share that provider's entries because the same provider at the same
address serves identical bytes. The payload key stays style-free; the styled cache is
per scheduler and carries the style revision. Style resources are keyed by provider and
address only. Without an installed cache the fetch goes straight to the provider.

### Time to live

Raster tiles, vector tiles and style resources share a 30-day default. The MapQuest
raster ceiling is 30 days, declared as `raster_tile_cache_ceiling_days` in the registry
and `MAPQUEST_RASTER_TILE_CACHE_CEILING_SECONDS` in the catalog. A tile pack's requested
time to live is clamped to the provider's declared ceiling, and the MapQuest raster
maximum zoom is 20 (`MAPQUEST_RASTER_TILE_MAXIMUM_ZOOM_LEVEL`). The wasm build installs
no disk tile cache and never reads either value.

### Migrations

Fingerprints are opaque bytes, so lookups need no column change. Pre-namespace rows
would stay pinned and unreachable, so a migration purges raster and pack rows once. Both
vector key builders fold into one namespace-aware builder, and the browser's memory
store follows the same key.

### The traffic cache

The traffic layer draws congestion-coloured flow polylines from whatever provider serves
`TrafficFlowProvider`; a settled camera asks for its own bounds, so every small pan and
revisit would pay without a cache. `rustic-maps-core::traffic_flow_cache` wraps any
traffic-flow provider with a grid-keyed, memory-bounded cache:

- **Cells, not boxes.** A request maps onto the web-mercator tile grid at zoom 12 (about
  10 km at the equator), so a city camera covers one or two cells.
- **One call per miss.** Missing or expired cells are fetched as their union bounding
  box in one provider call, stored per cell by each segment's first point. The caller
  gets what the provider answered for that ground plus fresh cells; the renderer clips
  any coarser difference.
- **Bounded.** At most 64 cells are kept, least recently used evicted, and an
  over-budget request is refused with a message naming the budget.
- **Fresh for five minutes** against the injected clock; a clock stepping backwards
  keeps entries fresh longer.
- **A host clock.** The browser's standard-library clock panics, so the caller supplies
  one: `Date.now()` in the browser, the system clock on native, a controllable counter
  in tests.
- **No lock across an await.** A request inspects cells under the lock, drops it for the
  provider call, and re-takes it to store the answer.

Both registration paths wrap the provider: `MapSdk`'s native
`register_traffic_flow_provider` and the browser's `configureProvider`. A rejected
configuration (an impossible grid zoom, a zero budget) leaves the provider serving
uncached. `trafficFlowCacheStatistics()` answers `{hitCount, missCount, entryCount,
evictionCount, segmentCount, gridZoomLevel, maximumEntryCount, timeToLiveSeconds}`, or
null while none is registered; the developer console shows those rows. The cache does
not cull overlay geometry on the CPU, prefetch neighbours, or share entries across
providers.

Tests: cell keying and clamping, a repeated request as a hit, a small pan inside one
cell as a hit, expiry by the injected clock, the entry budget with least-recently-used
eviction, the over-budget refusal and segment intersection; browser cases assert one
miss then one hit and that a traffic toggle plus a camera pan produce two refreshes but
one provider request.

## Tests and fixtures

### Committed payloads

Contract tests carry recorded wiremock payloads for every vendor, exported rather than
recorded live:

1. Copy each into `fixtures/{provider_key}/{purpose}.json` at the repository root;
   OpenStreetMap US fixtures live under `fixtures/openstreetmap-us/`, named by their
   descriptor.
2. Register the request pattern in the descriptor's `fixture_routes` with the vendor
   client's method and path pattern.
3. Serve it through `platform/web/serve.mjs` under
   `/providers/{provider_key}/{provider-relative path}`.
4. Point a native integration test at a loopback server carrying the same bytes; every
   vendor domain type exposes `with_base_url`.

A served contract with no committed payload is declared in `fixtureless_contracts`
instead of a route, as the live-only OpenStreetMap Standard raster base does.

The browser harness and native tests read the same bytes, so drift is one failing route.
A place-search route also pins the first suggestion, line and quality class, so the
browser suite asserts the mapping for every provider serving type-ahead.

| Provider | Geocoding | Routing | Traffic | Tiles |
|---|---|---|---|---|
| MapQuest | forward, reverse | directions, distance matrix | incidents, flow | raster (the shared rendered-tile set) |
| HERE | forward, reverse | route | incidents, flow | vector (a recorded tile shared with the other vector sources) |
| Google | forward, reverse | route | — | — |
| TomTom | forward, reverse | route | incidents, flow | raster (a recorded Map Display tile) |
| Mapbox | forward, reverse | route | — | vector (a recorded tile shared with the other vector sources) |
| Radar | forward, reverse | route | — | — |
| Photon | search, reverse | — | — | — |
| OSRM | — | route | — | — |
| Valhalla | — | route | — | — |
| OpenStreetMap Standard | — | — | — | live only, no committed fixture |

### Native bridge tests

`crates/rustic-maps-native-core/tests/vendor_provider_*.rs` drive an exported payload
through the vendor provider and the SDK bridge on a loopback server: forward and reverse
geocoding for the credentialed vendors, routing for the full-service and credentialed
vendors, traffic for the three traffic-serving providers, and tiles for TomTom's raster
fetch and HERE's and Mapbox's vector fetches. Keyless routing payloads run through the
browser harness.

The provider layer's suites prove each vendor requests the right URL and parses its
payload. The SDK tests only what this repository owns: bridge conversion and its added
or refused fields, catalog dispatch, registry descriptors and per-platform mirrors, and
the reference-application selection path from settings row to registered slot.

### Browser cases

Every case reads facts from `platform/providers.json` and touches no external network;
`network_guard.mjs` aborts any request leaving the harness origin.

- `live_provider.spec.mjs` registers a descriptor's provider against same-origin fixture
  routes and asserts the browser `fetch` transport parsed the response and filled the
  expected state.
- `keyless_place_provider.spec.mjs` registers the keyless place-search provider with a
  deployment address and asserts suggest and search map the recorded responses.
- `capability_provider_restore.spec.mjs` switches routing to the keyless provider, plans
  from the fixture, reloads and finds it serving.
- `live_raster_fallback.spec.mjs` proves the canvas asks the recorded same-origin
  fixtures first and reaches the live raster template only when an address has none.

Natively, the catalog constructs each key and reports its contracts; an unknown key
throws `ProviderNotConfigured` naming it; a refused credential leaves the previous
provider serving. The vector tests prove every provider declaring `vector_tiles`
installs on every target; two raster providers and two credentials on one cache file
never share a fingerprint, and the same holds for vector payloads and packs; a migration
test opens a pre-namespace cache, runs the purge and serves a fresh tile.

### The provider-name guard

`platform/web/tests/provider_name_guard.mjs` enforces that a provider name lives only in
its provider crate, fixture directory, the shared registry and a registration dispatch
arm. It scans the browser harness, the wasm sources, the shipped Android wrapper module
and the three native reference application shells, reading names from the registry.

`HERE`, `Google`, `Radar` and `Mapbox` are ordinary words: the guard matches those
display names case-sensitively and skips their lowercase keys, while every other name
keeps case-insensitive substring matching.

### Always-on gates

`node --test platform/web/tests/contract_sync.mjs` asserts the wasm TypeScript façade
against the UDL, `platform/web/tests/platform_parity_gate.mjs` enforces the
platform-parity floor, `node scripts/check_ux_parity.mjs` fails on token or error-text
drift, and the provider-name guard runs under Playwright's `globalSetup` and under `node
--test`.

## Related reading

- `Architecture.md` — the core, renderer and binding layout; `Browser.md` — the browser
  target, the wasm façade, the fixture server and the keyless raster fallback evidence.
- `Release.md` — package identities, distribution, artifact rules and the capture
  procedures.
