// A browser can expose WebGPU and still yield no usable adapter, or an
// adapter whose canvas cannot take a frame. `MapView.initialize()` documents
// that it fails in that case, and the page then takes its documented 2D
// tile-grid path. This spec installs a `navigator.gpu` shim (and a canvas
// shim) before any page script runs, so the page never reports
// `renderer_mode === 'gpu'` while its frames draw nothing.
import { expect, test, waitForMapTestReady } from './network_guard.mjs';

/** Renderer readiness budget shared with the other page suites. */
const RENDERER_READINESS_TIMEOUT_MILLISECONDS = 30_000;
/** Edge of the probe canvas a test builds to observe `initialize()` directly. */
const PROBE_CANVAS_EDGE_PIXELS = 64;
/** The interval that records every renderer mode the page reports. */
const RENDERER_MODE_SAMPLE_INTERVAL_MILLISECONDS = 5;

/**
 * Records the page's renderer mode and readiness ladder from before any page
 * script runs: the ladder's `ready` attribute is written only on the GPU path,
 * and the sampler keeps every distinct mode the page reports, so a transient
 * `gpu` mode cannot hide between polls.
 */
const RENDERER_OBSERVER_SOURCE = `
  window.__readiness_ladder = [];
  window.__renderer_mode_samples = [];
  const ladder_observer = new MutationObserver((records) => {
    for (const record of records) {
      if (
        record.target?.id === 'status-line' &&
        record.attributeName === 'data-readiness'
      ) {
        window.__readiness_ladder.push({
          from: record.oldValue,
          to: record.target.dataset.readiness,
        });
      }
    }
  });
  // The document element does not exist yet at init-script time (the script
  // runs on an empty document): observe document itself.
  ladder_observer.observe(document, {
    subtree: true,
    attributes: true,
    attributeFilter: ['data-readiness'],
  });
  setInterval(() => {
    const mode = window.mapRendererMode?.();
    if (
      typeof mode === 'string' &&
      !window.__renderer_mode_samples.includes(mode)
    ) {
      window.__renderer_mode_samples.push(mode);
    }
  }, ${RENDERER_MODE_SAMPLE_INTERVAL_MILLISECONDS});
`;

/**
 * A `navigator.gpu` that is present (WebGPU looks exposed) but whose adapter
 * request resolves null, the state the hosted runner reports.
 */
const NO_ADAPTER_SHIM_SOURCE = `
  Object.defineProperty(navigator, 'gpu', {
    configurable: true,
    get() {
      return {
        requestAdapter: async () => null,
        getPreferredCanvasFormat: () => 'bgra8unorm',
        wgslLanguageFeatures: new Set(),
      };
    },
  });
`;

/**
 * A browser with no `navigator.gpu` at all. wgpu's compiled WebGL2 backend
 * can still answer an adapter request there; the canvas documents WebGPU
 * only, so this must degrade rather than silently take that path.
 */
const NO_WEBGPU_PROPERTY_SHIM_SOURCE = `
  Object.defineProperty(navigator, 'gpu', {
    configurable: true,
    value: undefined,
  });
`;

/**
 * A real adapter whose canvas configuration always rejects: the browser
 * cannot present the surface, so `initialize()` must fail before the page
 * ever reports a GPU renderer.
 */
const UNCONFIGURABLE_CANVAS_SHIM_SOURCE = `
  if (globalThis.GPUCanvasContext) {
    GPUCanvasContext.prototype.configure = function () {
      throw new Error('shim: the canvas cannot be configured');
    };
  }
`;

/**
 * A canvas that accepts configuration and textures but composites no
 * presented frame: reading it through `drawImage` yields a transparent image.
 * This is the software-adapter state the hosted runner reports, where frames
 * draw reported tiles while the canvas stays blank.
 */
const NON_COMPOSITING_CANVAS_SHIM_SOURCE = `
  const original_draw_image = CanvasRenderingContext2D.prototype.drawImage;
  CanvasRenderingContext2D.prototype.drawImage = function (image, ...rest) {
    if (image instanceof HTMLCanvasElement && image.id === 'map-canvas') {
      return undefined;
    }
    return original_draw_image.call(this, image, ...rest);
  };
`;

/**
 * Waits for the page's documented renderer-mode resolution and returns it.
 *
 * @param {import('@playwright/test').Page} page The served playground.
 * @returns {Promise<string|null>} `'gpu'`, `'overlay'` or null if it never
 *   resolved.
 */
async function wait_for_renderer_mode(page) {
  await page.waitForFunction(
    () =>
      window.mapRendererMode?.() === 'gpu' ||
      window.mapRendererMode?.() === 'overlay',
    null,
    { timeout: RENDERER_READINESS_TIMEOUT_MILLISECONDS },
  );
  return page.evaluate(() => window.mapRendererMode?.() ?? null);
}

/**
 * Builds a fresh canvas and reports whether `initialize()` rejects on it.
 *
 * @param {import('@playwright/test').Page} page The served playground.
 * @returns {Promise<{rejected: boolean, message: string}>} The outcome and,
 *   on rejection, the binding's error message.
 */
async function probe_initialize(page) {
  return page.evaluate(async (canvas_edge_pixels) => {
    const canvas = document.createElement('canvas');
    canvas.width = canvas_edge_pixels;
    canvas.height = canvas_edge_pixels;
    canvas.style.position = 'fixed';
    canvas.style.left = '-10000px';
    document.body.append(canvas);
    try {
      const map_view = new window.mapTest.MapView(canvas);
      await map_view.initialize();
      return { rejected: false, message: '' };
    } catch (initialization_failure) {
      return {
        rejected: true,
        message: String(
          initialization_failure?.message ?? initialization_failure),
      };
    }
  }, PROBE_CANVAS_EDGE_PIXELS);
}

/**
 * Asserts the page took the 2D tile-grid path and never reported a GPU
 * renderer: the status line and diagnostics name the degradation, the ladder
 * never reached `ready`, no sampled mode was `gpu`, and the overlay canvas
 * carries painted background pixels instead of the transparent GPU overlay.
 *
 * @param {import('@playwright/test').Page} page The served playground.
 */
async function expect_overlay_degradation(page) {
  await page.goto('/?advanced');
  await waitForMapTestReady(page);
  expect(await wait_for_renderer_mode(page)).toBe('overlay');
  await expect
    .poll(
      () =>
        page.evaluate(
          () => document.getElementById('status-line').dataset.readiness),
      { timeout: RENDERER_READINESS_TIMEOUT_MILLISECONDS },
    )
    .toBe('degraded');
  const page_facts = await page.evaluate(() => {
    const overlay_canvas = document.getElementById('map-overlay');
    const overlay_context = overlay_canvas.getContext('2d');
    const center_pixel = overlay_context.getImageData(
      Math.floor(overlay_canvas.width / 2),
      Math.floor(overlay_canvas.height / 2),
      1,
      1,
    ).data;
    return {
      status_text: document.getElementById('status-line').textContent,
      diagnostics_text:
        document.getElementById('diagnostics-facts-lines').textContent,
      readiness_ladder: window.__readiness_ladder,
      renderer_mode_samples: window.__renderer_mode_samples,
      overlay_center_pixel: Array.from(center_pixel),
    };
  });
  expect(page_facts.status_text).toBe('Degraded: 2D grid');
  expect(page_facts.diagnostics_text).toContain('mode overlay');
  expect(page_facts.diagnostics_text).toContain('WebGPU unavailable');
  // The readiness ladder flips to `ready` only on the GPU path; a transient
  // GPU renderer would leave that record behind.
  expect(
    page_facts.readiness_ladder.every((record) => record.to !== 'ready'),
  ).toBe(true);
  expect(page_facts.renderer_mode_samples).not.toContain('gpu');
  // GPU mode clears the overlay to transparent unless its debug grid is on;
  // an opaque center pixel is the 2D tile grid painting the scene.
  expect(page_facts.overlay_center_pixel[3]).toBe(255);
}

test.describe('a browser with WebGPU but no usable adapter', () => {
  test.beforeEach(async ({ page }) => {
    await page.addInitScript(RENDERER_OBSERVER_SOURCE);
    await page.addInitScript(NO_ADAPTER_SHIM_SOURCE);
  });

  test('initialize rejects and the page reports the 2D tile grid', async ({
    page,
  }) => {
    await expect_overlay_degradation(page);
    const probe = await probe_initialize(page);
    expect(probe.rejected).toBe(true);
    expect(probe.message).toContain('WebGPU adapter');
  });
});

test.describe('a browser without a WebGPU property', () => {
  test.beforeEach(async ({ page }) => {
    await page.addInitScript(RENDERER_OBSERVER_SOURCE);
    await page.addInitScript(NO_WEBGPU_PROPERTY_SHIM_SOURCE);
  });

  test('does not silently accept the compiled WebGL2 adapter', async ({
    page,
  }) => {
    await expect_overlay_degradation(page);
    const probe = await probe_initialize(page);
    expect(probe.rejected).toBe(true);
    expect(/WebGPU|GPU surface/i.test(probe.message)).toBe(true);
  });
});

test.describe('a browser whose canvas cannot be configured', () => {
  test.beforeEach(async ({ page }) => {
    await page.addInitScript(RENDERER_OBSERVER_SOURCE);
    await page.addInitScript(UNCONFIGURABLE_CANVAS_SHIM_SOURCE);
  });

  test('initialize rejects before the page reports a GPU renderer', async ({
    page,
  }) => {
    await expect_overlay_degradation(page);
    const probe = await probe_initialize(page);
    expect(probe.rejected).toBe(true);
  });
});

test.describe('a canvas that composites no presented frame', () => {
  test.beforeEach(async ({ page }) => {
    await page.addInitScript(RENDERER_OBSERVER_SOURCE);
    await page.addInitScript(NON_COMPOSITING_CANVAS_SHIM_SOURCE);
  });

  test('the presented-frame probe degrades before any frame is reported', async ({
    page,
  }) => {
    await expect_overlay_degradation(page);
  });
});
