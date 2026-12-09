package com.rusticmaps.sdk.referenceapplication

import com.rusticmaps.sdk.referenceapplication.ReferenceApplicationState.HomeSheetState
import com.rusticmaps.sdk.referenceapplication.ReferenceApplicationState.SheetContentMode

/**
 * The home sheet's state machine (docs/ReferenceAppUX.md §1/§4.2): the sheet's
 * peek/half/full fold, whether it carries the home content or the search view,
 * and the grabber's drag accumulation and settle threshold.
 *
 * [ReferenceApplicationState] owns one instance and mirrors [sheetState] and
 * [contentMode] into Compose snapshot state after every transition, so the
 * screen recomposes while this class stays pure Kotlin: it imports no Compose
 * type and runs in a JVM unit test. The fold and the content mode last for the
 * session only; the drag accumulation is remembered just until the gesture
 * settles or the grabber leaves composition.
 */
class HomeSheetStateMachine {
    /** The sheet's current fold: peek, half or full. */
    var sheetState: HomeSheetState = HomeSheetState.PEEK
        private set

    /** Which content the sheet carries: the home content or the search view. */
    var contentMode: SheetContentMode = SheetContentMode.HOME
        private set

    /**
     * The vertical travel the grabber has accumulated in an in-flight drag, in
     * screen pixels. A negative value is travel toward the top edge (grow); a
     * positive value is travel toward the bottom edge (shrink).
     */
    var dragAccumulationPixels: Float = 0f
        private set

    /**
     * The grabber's tap: cycle the fold peek → half → full → half. The full
     * fold steps back to half rather than wrapping to peek, so a tap never
     * collapses the sheet in one gesture.
     */
    fun advanceState() {
        sheetState = when (sheetState) {
            HomeSheetState.PEEK -> HomeSheetState.HALF
            HomeSheetState.HALF -> HomeSheetState.FULL
            HomeSheetState.FULL -> HomeSheetState.HALF
        }
    }

    /** Requests a fold directly (a drag settle or the controller's own call). */
    fun requestState(requestedSheetState: HomeSheetState) {
        sheetState = requestedSheetState
    }

    /**
     * The search view's entry (§4.2): the sheet carries search content at the
     * full fold, so the searched field and its results have the whole sheet.
     */
    fun openSearch() {
        contentMode = SheetContentMode.SEARCH
        sheetState = HomeSheetState.FULL
    }

    /** Returns from the search view to the home content at the half fold. */
    fun dismissSearch() {
        contentMode = SheetContentMode.HOME
        sheetState = HomeSheetState.HALF
    }

    /**
     * The platform back affordance's sheet step (§4.2): the search view
     * returns to the home content at the half fold, and a grown home sheet
     * steps down to peek. A peek home sheet is left untouched.
     *
     * @return whether this step changed the sheet state.
     */
    fun collapseTowardPeek(): Boolean {
        if (contentMode == SheetContentMode.SEARCH) {
            dismissSearch()
            return true
        }
        if (sheetState != HomeSheetState.PEEK) {
            requestState(HomeSheetState.PEEK)
            return true
        }
        return false
    }

    /**
     * Adds one drag callback's vertical travel to the in-flight accumulation.
     * The value is signed: a negative [dragDistancePixels] grows the sheet,
     * a positive one shrinks it.
     */
    fun recordDrag(dragDistancePixels: Float) {
        dragAccumulationPixels += dragDistancePixels
    }

    /**
     * Settles the in-flight grabber drag against [switchDistancePixels]: a
     * negative travel of at least that distance requests the next fold up, a
     * positive travel of at least that distance requests the next fold down,
     * and shorter travel changes nothing. The threshold is inclusive and the
     * accumulation resets on every settle, so a below-threshold drag never
     * carries into the next one.
     *
     * @return the fold the settle requests, or null when the travel stayed
     *   below the threshold and no transition follows.
     */
    fun settleDrag(switchDistancePixels: Float): HomeSheetState? {
        val accumulatedPixels = dragAccumulationPixels
        dragAccumulationPixels = 0f
        return when {
            accumulatedPixels <= -switchDistancePixels -> stateAfterGrabberStep(grow = true)
            accumulatedPixels >= switchDistancePixels -> stateAfterGrabberStep(grow = false)
            else -> null
        }
    }

    /**
     * Discards an unfinished drag's travel, for a grabber that leaves
     * composition before its gesture settles.
     */
    fun resetDragAccumulation() {
        dragAccumulationPixels = 0f
    }

    /**
     * The fold one grabber step requests in [grow]'s direction, mirroring the
     * gesture's one-step rule: peek grows to half, half grows to full, full
     * holds at full; full shrinks to half, half shrinks to peek, and peek
     * holds at peek.
     */
    private fun stateAfterGrabberStep(grow: Boolean): HomeSheetState = when (sheetState) {
        HomeSheetState.PEEK -> if (grow) HomeSheetState.HALF else HomeSheetState.PEEK
        HomeSheetState.HALF -> if (grow) HomeSheetState.FULL else HomeSheetState.PEEK
        HomeSheetState.FULL -> if (grow) HomeSheetState.FULL else HomeSheetState.HALF
    }
}
