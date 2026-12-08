// The owner-reported long-distance trip: a keyless visitor plans the
// recorded Paris → Dijon drive from the artifact and the simulated trip
// keeps the turn banner advancing instead of freezing on one distance.
// The endpoints are recorded-trip places, not suggestion chips, so the
// plan resolves from their own recorded coordinates and route.
import {
  expect,
  skip_without_gpu_renderer,
  test,
  waitForMapTestReady,
} from './network_guard.mjs';

/** The guidance settle budget, matching the other navigation specs. */
const GUIDANCE_SETTLE_TIMEOUT_MILLISECONDS = 20_000;

/**
 * How long the banner is observed after the trip starts. The trip dispatches
 * a fix every 250 ms, so this window carries many fixes; the reported freeze
 * held one distance for over a minute.
 */
const BANNER_OBSERVATION_WINDOW_MILLISECONDS = 20_000;

/** The sampling interval inside the observation window. */
const BANNER_SAMPLE_INTERVAL_MILLISECONDS = 250;

/**
 * The distinct banner distances the trip must show inside the window. A
 * software-rendered runner advances fewer distance bands than a GPU one in
 * the same wall time, so the honest threshold is that the phrase changes at
 * all; the step-index and travelled-distance assertions carry the stronger
 * progression proof.
 */
const MINIMUM_DISTINCT_BANNER_DISTANCES = 2;

test.setTimeout(90_000);

test('a keyless visitor plans the recorded Paris to Dijon trip and the banner advances', async ({
  page,
}) => {
  await page.goto('/');
  await waitForMapTestReady(page);
  if (await skip_without_gpu_renderer(
    page,
    'headless WebGPU unavailable; the recorded trip runs on the GPU renderer',
  )) {
    return;
  }

  // Both endpoints are recorded-trip places: typing their exact names
  // resolves them keylessly, without applying a provider key.
  await page.locator('#trip-origin-input').fill('Paris');
  await page.locator('#trip-destination-input').fill('Dijon');
  await expect(page.locator('#trip-plan-route-control')).toBeEnabled();
  await page.locator('#trip-plan-route-control').click();
  await expect(page.locator('#trip-route-result')).toContainText(
    'Paris → Dijon');
  await expect(page.locator('#trip-route-result')).toContainText(
    'Recorded demo route, automobile, fastest');
  await expect(page.locator('#provider-credential-status')).toContainText(
    'Recorded demo route ready');

  // Starting the trip walks the recorded route through the wasm Navigator.
  await page.locator('#follow-demo-start-control').click();
  await expect
    .poll(() => page.evaluate(() => window.mapNavigationSnapshot()?.phase), {
      timeout: GUIDANCE_SETTLE_TIMEOUT_MILLISECONDS,
    })
    .toBe('navigating');

  // The banner's distance is the active maneuver's own distance. The
  // reported freeze held one distance for over a minute; sampling the
  // rendered phrase and the step index over the window proves the trip
  // walks through several distance bands and maneuvers instead.
  const first_read = await page.evaluate(() => ({
    step_index: window.mapNavigationSnapshot()?.currentStepIndex ?? 0,
    travelled_meters: window.mapFollowDemoState()?.travelledMeters ?? 0,
    distance_to_next_maneuver_meters:
      window.mapNavigationSnapshot()?.instruction.progress
        .distanceToNextManeuverMeters,
  }));
  expect(first_read.distance_to_next_maneuver_meters).toBeGreaterThan(0);

  // Sampling runs inside the page so the host's round-trip latency cannot
  // thin the window: the banner and the snapshot are read together every
  // quarter second, which is the trip's own fix cadence.
  await page.evaluate((sample_interval_milliseconds) => {
    window.__recordedTripBannerSamples = [];
    window.__recordedTripBannerSampleTimer = setInterval(() => {
      const snapshot = window.mapNavigationSnapshot();
      window.__recordedTripBannerSamples.push({
        banner_distance_phrase_text:
          document.getElementById('banner-distance-phrase-text').textContent,
        step_index: snapshot?.currentStepIndex ?? -1,
        travelled_meters: window.mapFollowDemoState()?.travelledMeters ?? 0,
        distance_to_next_maneuver_meters:
          snapshot?.instruction?.progress?.distanceToNextManeuverMeters
            ?? null,
      });
    }, sample_interval_milliseconds);
  }, BANNER_SAMPLE_INTERVAL_MILLISECONDS);
  await page.waitForTimeout(BANNER_OBSERVATION_WINDOW_MILLISECONDS);
  const banner_samples = await page.evaluate(() => {
    clearInterval(window.__recordedTripBannerSampleTimer);
    return window.__recordedTripBannerSamples;
  });
  expect(banner_samples.length).toBeGreaterThan(0);

  const banner_distance_phrases = new Set(
    banner_samples
      .map((sample) => sample.banner_distance_phrase_text)
      .filter((phrase) => phrase !== ''));
  const furthest_step_index = Math.max(
    ...banner_samples.map((sample) => sample.step_index));
  const furthest_travelled_meters = Math.max(
    ...banner_samples.map((sample) => sample.travelled_meters));
  const sampled_maneuver_distances = banner_samples
    .map((sample) => sample.distance_to_next_maneuver_meters)
    .filter((distance) => distance !== null);
  expect(banner_distance_phrases.size)
    .toBeGreaterThanOrEqual(MINIMUM_DISTINCT_BANNER_DISTANCES);
  // The trip must actually move: a software-rendered runner dispatches far
  // fewer fixes than a GPU one, so the freeze proof is the walker's own
  // travel, not a fixed distance budget.
  expect(furthest_travelled_meters)
    .toBeGreaterThan(first_read.travelled_meters + 0.5);
  // Guidance must progress: either the step advances or the distance to the
  // next maneuver falls. Either is impossible while the banner is frozen.
  const maneuver_distance_fell = sampled_maneuver_distances.length > 0
    && Math.min(...sampled_maneuver_distances)
      < first_read.distance_to_next_maneuver_meters;
  expect(furthest_step_index > first_read.step_index || maneuver_distance_fell)
    .toBe(true);

  // Stop ends the trip; the page is not left holding a 315 km replay timer.
  await page.locator('#follow-demo-start-control').click();
  await expect
    .poll(() => page.evaluate(() => window.mapFollowDemoState().phase), {
      timeout: GUIDANCE_SETTLE_TIMEOUT_MILLISECONDS,
    })
    .toBe('disengaged');
});
