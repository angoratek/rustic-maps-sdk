package com.angoratek.rusticmaps

import org.junit.Assert.assertEquals
import org.junit.Test

/**
 * Unit cover for the surface-inset rule under edge-to-edge drawing.
 *
 * The host merges the surface insets JavaScript passes with the window's
 * system-bar insets by taking the larger value per edge, and the vertical
 * pair is the amount removed from the surface height. The host view itself
 * cannot be constructed in a plain JVM test (it owns a `SurfaceView`), so the
 * arithmetic it applies is pinned here.
 */
class MapsSdkSurfaceInsetsTest {
    private val systemBars = SurfaceInsets(
        leftPixels = 0,
        topPixels = 72,
        rightPixels = 0,
        bottomPixels = 48,
    )

    @Test
    fun theSystemBarsInsetTheSurfaceWhenTheHostPassesNoSurfaceInsets() {
        assertEquals(
            "a consumer that passes no props must still clear the system bars",
            systemBars,
            SurfaceInsets.largerOf(SurfaceInsets.NONE, systemBars),
        )
    }

    @Test
    fun theReferenceShellInsetsAreNotDoubled() {
        assertEquals(
            "passing the same system-bar values from JavaScript must not stack",
            systemBars,
            SurfaceInsets.largerOf(systemBars, systemBars),
        )
    }

    @Test
    fun theLargerHostInsetWinsPerEdge() {
        val hostInsets = SurfaceInsets(
            leftPixels = 24,
            topPixels = 120,
            rightPixels = 0,
            bottomPixels = 0,
        )

        assertEquals(
            SurfaceInsets(
                leftPixels = 24,
                topPixels = 120,
                rightPixels = 0,
                bottomPixels = 48,
            ),
            SurfaceInsets.largerOf(hostInsets, systemBars),
        )
    }

    @Test
    fun theVerticalInsetsAreTheAmountRemovedFromTheSurfaceHeight() {
        assertEquals(
            120,
            SurfaceInsets.largerOf(SurfaceInsets.NONE, systemBars).verticalPixels,
        )
    }
}
