package com.angoratek.rusticmaps

/**
 * The physical-pixel insets that keep the map surface clear of the device's
 * system bars.
 *
 * The surface extent is the host view's laid-out size minus the padding its
 * insets apply. Two sources contribute that padding: the inset values a host
 * passes from JavaScript (`topBarInsetPixels` and the three sibling props)
 * and the window's own system-bar insets reported through
 * [android.view.WindowInsets]. The larger value per edge is used, so a
 * consumer that passes nothing still gets an inset-aware surface when the
 * activity draws edge-to-edge, while a host that already passes the
 * system-bar insets (the reference shell) is never inset twice.
 */
internal data class SurfaceInsets(
    /** Inset from the left edge, in physical pixels. */
    val leftPixels: Int,
    /** Inset from the top edge, in physical pixels. */
    val topPixels: Int,
    /** Inset from the right edge, in physical pixels. */
    val rightPixels: Int,
    /** Inset from the bottom edge, in physical pixels. */
    val bottomPixels: Int,
) {
    /** The vertical extent the insets remove from the surface's height. */
    val verticalPixels: Int
        get() = topPixels + bottomPixels

    companion object {
        /** No inset on any edge. */
        val NONE: SurfaceInsets = SurfaceInsets(0, 0, 0, 0)

        /**
         * The larger value per edge, the rule that keeps a host-passed
         * system-bar inset and the window's own system-bar inset from
         * stacking.
         */
        fun largerOf(first: SurfaceInsets, second: SurfaceInsets): SurfaceInsets =
            SurfaceInsets(
                leftPixels = maxOf(first.leftPixels, second.leftPixels),
                topPixels = maxOf(first.topPixels, second.topPixels),
                rightPixels = maxOf(first.rightPixels, second.rightPixels),
                bottomPixels = maxOf(first.bottomPixels, second.bottomPixels),
            )
    }
}
