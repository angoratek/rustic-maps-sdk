package com.rusticmaps.sdk.referenceapplication

import com.rusticmaps.sdk.referenceapplication.ReferenceApplicationState.HomeSheetState
import com.rusticmaps.sdk.referenceapplication.ReferenceApplicationState.SheetContentMode
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * Unit tests of the home sheet's state machine (docs/ReferenceAppUX.md
 * §1/§4.2): the peek/half/full tap cycle and direct requests, the search
 * view's entry and exit, the back step toward peek, and the grabber's drag
 * accumulation with its inclusive settle threshold and reset rules. Pure
 * Kotlin; no test composes the screen or reaches the network.
 */
class HomeSheetStateTest {
    @Test
    fun `the sheet starts peeked on home content`() {
        val stateMachine = HomeSheetStateMachine()

        assertEquals(HomeSheetState.PEEK, stateMachine.sheetState)
        assertEquals(SheetContentMode.HOME, stateMachine.contentMode)
        assertEquals(0f, stateMachine.dragAccumulationPixels, 0f)
    }

    @Test
    fun `a grabber tap cycles peek half full half`() {
        val stateMachine = HomeSheetStateMachine()

        stateMachine.advanceState()
        assertEquals(HomeSheetState.HALF, stateMachine.sheetState)

        stateMachine.advanceState()
        assertEquals(HomeSheetState.FULL, stateMachine.sheetState)

        // Full steps back to half rather than wrapping to peek.
        stateMachine.advanceState()
        assertEquals(HomeSheetState.HALF, stateMachine.sheetState)
    }

    @Test
    fun `a tap never changes the content mode`() {
        val stateMachine = HomeSheetStateMachine()

        stateMachine.advanceState()

        assertEquals(SheetContentMode.HOME, stateMachine.contentMode)
    }

    @Test
    fun `a requested fold is applied directly`() {
        val stateMachine = HomeSheetStateMachine()

        stateMachine.requestState(HomeSheetState.FULL)
        assertEquals(HomeSheetState.FULL, stateMachine.sheetState)

        stateMachine.requestState(HomeSheetState.PEEK)
        assertEquals(HomeSheetState.PEEK, stateMachine.sheetState)
    }

    @Test
    fun `the search view opens at full with search content`() {
        val stateMachine = HomeSheetStateMachine()

        stateMachine.openSearch()

        assertEquals(SheetContentMode.SEARCH, stateMachine.contentMode)
        assertEquals(HomeSheetState.FULL, stateMachine.sheetState)
    }

    @Test
    fun `dismissing the search returns home at half`() {
        val stateMachine = HomeSheetStateMachine()
        stateMachine.openSearch()

        stateMachine.dismissSearch()

        assertEquals(SheetContentMode.HOME, stateMachine.contentMode)
        assertEquals(HomeSheetState.HALF, stateMachine.sheetState)
    }

    @Test
    fun `back from the search returns home at half`() {
        val stateMachine = HomeSheetStateMachine()
        stateMachine.openSearch()

        val collapsed = stateMachine.collapseTowardPeek()

        assertTrue(collapsed)
        assertEquals(SheetContentMode.HOME, stateMachine.contentMode)
        assertEquals(HomeSheetState.HALF, stateMachine.sheetState)
    }

    @Test
    fun `back from half or full collapses to peek`() {
        val stateMachine = HomeSheetStateMachine()

        stateMachine.requestState(HomeSheetState.HALF)
        assertTrue(stateMachine.collapseTowardPeek())
        assertEquals(HomeSheetState.PEEK, stateMachine.sheetState)

        stateMachine.requestState(HomeSheetState.FULL)
        assertTrue(stateMachine.collapseTowardPeek())
        assertEquals(HomeSheetState.PEEK, stateMachine.sheetState)
    }

    @Test
    fun `back from a peek home sheet changes nothing`() {
        val stateMachine = HomeSheetStateMachine()

        val collapsed = stateMachine.collapseTowardPeek()

        assertFalse(collapsed)
        assertEquals(HomeSheetState.PEEK, stateMachine.sheetState)
        assertEquals(SheetContentMode.HOME, stateMachine.contentMode)
    }

    @Test
    fun `drag travel accumulates across callbacks`() {
        val stateMachine = HomeSheetStateMachine()

        stateMachine.recordDrag(-20f)
        stateMachine.recordDrag(-20f)

        assertEquals(-40f, stateMachine.dragAccumulationPixels, 0f)
        assertEquals(HomeSheetState.HALF, stateMachine.settleDrag(40f))
    }

    @Test
    fun `drag below the switch threshold changes nothing and resets`() {
        val stateMachine = HomeSheetStateMachine()
        stateMachine.recordDrag(-39f)

        assertNull(stateMachine.settleDrag(40f))
        assertEquals(HomeSheetState.PEEK, stateMachine.sheetState)
        assertEquals(0f, stateMachine.dragAccumulationPixels, 0f)

        // The discarded travel never carries into the next gesture.
        assertNull(stateMachine.settleDrag(40f))
        assertEquals(HomeSheetState.PEEK, stateMachine.sheetState)
    }

    @Test
    fun `a drag at the negative threshold grows one fold`() {
        val stateMachine = HomeSheetStateMachine()
        stateMachine.recordDrag(-40f)

        assertEquals(HomeSheetState.HALF, stateMachine.settleDrag(40f))
    }

    @Test
    fun `a drag at the positive threshold shrinks one fold`() {
        val stateMachine = HomeSheetStateMachine()
        stateMachine.requestState(HomeSheetState.HALF)
        stateMachine.recordDrag(40f)

        assertEquals(HomeSheetState.PEEK, stateMachine.settleDrag(40f))
    }

    @Test
    fun `a drag past the threshold steps the fold by one`() {
        val stateMachine = HomeSheetStateMachine()
        stateMachine.recordDrag(-100f)

        assertEquals(HomeSheetState.HALF, stateMachine.settleDrag(40f))

        // The controller applies the requested fold before the next gesture.
        stateMachine.requestState(HomeSheetState.HALF)
        stateMachine.recordDrag(-100f)
        assertEquals(HomeSheetState.FULL, stateMachine.settleDrag(40f))
    }

    @Test
    fun `a full sheet grows to itself and shrinks to half`() {
        val stateMachine = HomeSheetStateMachine()
        stateMachine.requestState(HomeSheetState.FULL)

        stateMachine.recordDrag(-80f)
        // A grow request at full still resolves to full, so the controller
        // refreshes the plan surface even though the fold does not change.
        assertEquals(HomeSheetState.FULL, stateMachine.settleDrag(40f))

        stateMachine.recordDrag(80f)
        assertEquals(HomeSheetState.HALF, stateMachine.settleDrag(40f))
    }

    @Test
    fun `a peek sheet shrinks to itself and grows to half`() {
        val stateMachine = HomeSheetStateMachine()

        stateMachine.recordDrag(80f)
        assertEquals(HomeSheetState.PEEK, stateMachine.settleDrag(40f))

        stateMachine.recordDrag(-80f)
        assertEquals(HomeSheetState.HALF, stateMachine.settleDrag(40f))
    }

    @Test
    fun `a mixed-direction drag below the threshold changes nothing`() {
        val stateMachine = HomeSheetStateMachine()
        stateMachine.recordDrag(-30f)
        stateMachine.recordDrag(15f)

        assertNull(stateMachine.settleDrag(40f))
        assertEquals(HomeSheetState.PEEK, stateMachine.sheetState)
    }

    @Test
    fun `the accumulation resets after every settle`() {
        val stateMachine = HomeSheetStateMachine()
        stateMachine.recordDrag(-80f)
        stateMachine.settleDrag(40f)

        assertEquals(0f, stateMachine.dragAccumulationPixels, 0f)

        // The next settle starts from empty, so a small travel does nothing.
        stateMachine.recordDrag(-10f)
        assertNull(stateMachine.settleDrag(40f))
    }

    @Test
    fun `discarding an unfinished drag clears the accumulation`() {
        val stateMachine = HomeSheetStateMachine()
        stateMachine.recordDrag(-80f)

        stateMachine.resetDragAccumulation()

        assertEquals(0f, stateMachine.dragAccumulationPixels, 0f)
        assertNull(stateMachine.settleDrag(40f))
        assertEquals(HomeSheetState.PEEK, stateMachine.sheetState)
    }
}
