// The explicit keyless-provider path in the browser trip planner: with no
// selection the demo stays on the shared artifact's demo places and recorded
// routes, but a visitor who selects a keyless search or routing provider can
// resolve arbitrary field text through it and plan through it. Every provider
// fact (key, display name, fixture routes) comes from
// `platform/providers.json`; the committed same-origin fixtures answer every
// request, so nothing here touches the network and no vendor path is named.
import { readFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import {
  expect,
  skip_without_gpu_renderer,
  test,
  waitForMapTestReady,
} from './network_guard.mjs';

const TEST_DIRECTORY = path.dirname(fileURLToPath(import.meta.url));
const REPOSITORY_ROOT = path.resolve(TEST_DIRECTORY, '..', '..', '..');
const PROVIDERS_REGISTRY = JSON.parse(
  readFileSync(path.join(REPOSITORY_ROOT, 'platform', 'providers.json'), 'utf8'),
);
const FIXTURE_BASE_PATH = PROVIDERS_REGISTRY.fixture_base_path;

/** The registry's keyless place-search descriptor. */
const KEYLESS_SEARCH_DESCRIPTOR = PROVIDERS_REGISTRY.providers.find(
  (descriptor) =>
    descriptor.registration_available?.wasm === true
    && descriptor.credential_label === ''
    && descriptor.served_contracts.includes('place_search'),
);
if (KEYLESS_SEARCH_DESCRIPTOR === undefined) {
  throw new Error('the registry declares no keyless place-search provider for wasm');
}
/** The registry's keyless routing descriptor. */
const KEYLESS_ROUTING_DESCRIPTOR = PROVIDERS_REGISTRY.providers.find(
  (descriptor) =>
    descriptor.registration_available?.wasm === true
    && descriptor.credential_label === ''
    && descriptor.served_contracts.includes('routing'),
);
if (KEYLESS_ROUTING_DESCRIPTOR === undefined) {
  throw new Error('the registry declares no keyless routing provider for wasm');
}
/** The committed search fixture and its declared expectation. */
const SEARCH_FIXTURE_ROUTE = KEYLESS_SEARCH_DESCRIPTOR.fixture_routes.find(
  (fixture_route) => fixture_route.purpose === 'search',
);
if (SEARCH_FIXTURE_ROUTE === undefined) {
  throw new Error('the keyless search descriptor declares no search fixture route');
}
const EXPECTED_SUGGESTION_TEXT = SEARCH_FIXTURE_ROUTE.expectations.suggestion_text;
/** Free-form query text that names no demo place exactly. */
const ARBITRARY_ORIGIN_QUERY = 'Capitol';
/** Query text that matches no demo place at all (the implicit-default guard). */
const DEMO_NO_MATCH_QUERY = 'Zzyzx';
/** The demo place the destination resolves without a provider. */
const DEMO_DESTINATION_NAME = 'Tower Bridge';

/** Records same-origin fixture request paths for the two providers under test. */
function record_provider_fixture_requests(page) {
  const request_paths = [];
  const prefixes = [KEYLESS_SEARCH_DESCRIPTOR, KEYLESS_ROUTING_DESCRIPTOR].map(
    (descriptor) => `${FIXTURE_BASE_PATH}/${descriptor.provider_key}/`,
  );
  const harness_origin = new URL(page.url()).origin;
  page.on('request', (request) => {
    const request_url = new URL(request.url());
    if (request_url.origin !== harness_origin) return;
    const matching_prefix = prefixes.find(
      (prefix) => request_url.pathname.startsWith(prefix),
    );
    if (matching_prefix === undefined) return;
    request_paths.push({
      provider_key: matching_prefix
        .slice(`${FIXTURE_BASE_PATH}/`.length)
        .replace(/\/$/, ''),
      request_path: decodeURIComponent(
        request_url.pathname.slice(matching_prefix.length),
      ),
    });
  });
  return request_paths;
}

/** Opens the settings sheet when it is closed. */
async function open_settings(page) {
  // The capability rows are populated after the readiness ladder settles;
  // opening the modal first pauses the map surface's first frame on a
  // software renderer, so the rows would stay empty.
  await page.waitForFunction(
    () => ['ready', 'degraded'].includes(
      document.getElementById('status-line')?.dataset.readiness ?? '',
    ),
    null,
    { timeout: 60_000 },
  );
  const settings_dialog = page.locator('#settings-dialog');
  if (!(await settings_dialog.evaluate((element) => element.open))) {
    await page.locator('#settings-control').click();
  }
  await expect(settings_dialog).toBeVisible();
}

/** Closes the settings sheet; the trip planner lives behind it. */
async function close_settings(page) {
  const settings_dialog = page.locator('#settings-dialog');
  if (await settings_dialog.evaluate((element) => element.open)) {
    await page.keyboard.press('Escape');
  }
  await expect(settings_dialog).toBeHidden();
}

/** Selects one descriptor through its capability picker. */
async function select_capability_descriptor(page, capability_key, descriptor) {
  const picker = page.locator(`#capability-provider-select-${capability_key}`);
  const ready_text = `${descriptor.display_name} · Ready`;
  await expect(
    picker.locator(`option[data-provider-key="${descriptor.provider_key}"]`),
  ).toHaveText(ready_text, { timeout: 15_000 });
  await picker.selectOption(descriptor.provider_key);
  await expect(
    page.locator(`#capability-provider-serving-${capability_key}`),
  ).toHaveText(ready_text, { timeout: 15_000 });
}

/** The distance phrase the route card renders (metric, one decimal). */
function distance_phrase(distance_meters) {
  return distance_meters < 1000
    ? `${Math.round(distance_meters)} m`
    : `${(distance_meters / 1000).toFixed(1)} km`;
}

/** The duration phrase the route card renders (minutes and seconds). */
function duration_phrase(duration_seconds) {
  const whole_minutes = Math.floor(duration_seconds / 60);
  const remainder_seconds = duration_seconds - whole_minutes * 60;
  return whole_minutes > 0
    ? `${whole_minutes} min ${Math.round(remainder_seconds)} s`
    : `${Math.round(remainder_seconds)} s`;
}

/** The committed route record the fixture route serving a path returns. */
function recorded_route_for(request_path) {
  const fixture_route = KEYLESS_ROUTING_DESCRIPTOR.fixture_routes.find(
    (candidate_route) =>
      new RegExp(candidate_route.path_pattern).test(request_path),
  );
  if (fixture_route === undefined) {
    throw new Error(`no committed routing fixture matches ${request_path}`);
  }
  return JSON.parse(
    readFileSync(path.join(REPOSITORY_ROOT, fixture_route.fixture), 'utf8'),
  ).routes[0];
}

test.beforeEach(async ({ page }) => {
  await page.goto('/?useProviderFixtures');
  await waitForMapTestReady(page);
  await skip_without_gpu_renderer(
    page,
    'headless WebGPU unavailable; the plan search and route need the GPU renderer',
  );
});

test('without a selection the demo stays on demo places and spends no provider call', async ({
  page,
}) => {
  const request_paths = record_provider_fixture_requests(page);

  await page.locator('#trip-origin-input').fill(DEMO_NO_MATCH_QUERY);
  await page.locator('#trip-origin-search-control').click();
  await expect(page.locator('#provider-credential-status')).toContainText(
    'No demo place matches the origin');
  await expect(page.locator('#trip-search-results')).toBeVisible();
  // No provider was selected, so the demo places answered and no fixture
  // request was spent.
  expect(request_paths).toEqual([]);
});

test('an explicitly selected keyless search provider resolves arbitrary field text', async ({
  page,
}) => {
  const request_paths = record_provider_fixture_requests(page);
  await open_settings(page);
  await select_capability_descriptor(page, 'place_search', KEYLESS_SEARCH_DESCRIPTOR);
  await close_settings(page);

  await page.locator('#trip-origin-input').fill(ARBITRARY_ORIGIN_QUERY);
  await page.locator('#trip-origin-search-control').click();

  const result_buttons = page.locator('#trip-search-results button');
  await expect
    .poll(() => request_paths.filter((entry) => entry.provider_key ===
      KEYLESS_SEARCH_DESCRIPTOR.provider_key).length, { timeout: 15_000 })
    .toBeGreaterThan(0);
  await expect(result_buttons.first()).toContainText(EXPECTED_SUGGESTION_TEXT);
  await expect(result_buttons.first()).not.toContainText('demo place');
});

test('an explicitly selected keyless routing provider plans resolved arbitrary text', async ({
  page,
}) => {
  const request_paths = record_provider_fixture_requests(page);
  await open_settings(page);
  await select_capability_descriptor(page, 'place_search', KEYLESS_SEARCH_DESCRIPTOR);
  await select_capability_descriptor(page, 'routing', KEYLESS_ROUTING_DESCRIPTOR);
  await close_settings(page);

  // The origin is arbitrary text resolved by the search provider on Plan
  // route; the destination is an exact demo place, so the plan proves both
  // resolution paths and the live routing provider.
  await page.locator('#trip-origin-input').fill(ARBITRARY_ORIGIN_QUERY);
  await page.locator('#trip-destination-input').fill(DEMO_DESTINATION_NAME);
  await page.locator('#trip-plan-route-control').click();

  await expect(page.locator('#trip-route-result')).toBeVisible();
  await expect(page.locator('#trip-route-result')).toContainText(
    EXPECTED_SUGGESTION_TEXT);
  await expect(page.locator('#trip-route-result')).toContainText(
    DEMO_DESTINATION_NAME);
  // A live provider plan carries no recorded-route note; a fallback would.
  await expect(page.locator('#trip-route-note')).toBeHidden();

  const routing_request = request_paths.find(
    (entry) => entry.provider_key === KEYLESS_ROUTING_DESCRIPTOR.provider_key,
  );
  expect(routing_request).toBeDefined();
  const recorded_route = recorded_route_for(routing_request.request_path);
  await expect(page.locator('#trip-route-facts')).toHaveText(
    `${distance_phrase(recorded_route.distance)} · `
      + `${duration_phrase(recorded_route.duration)}`);
});
