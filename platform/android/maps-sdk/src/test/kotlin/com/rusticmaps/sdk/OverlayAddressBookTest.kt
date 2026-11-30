package com.rusticmaps.sdk

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import uniffi.rustic_maps.GeographicCoordinate
import uniffi.rustic_maps.MapOverlay
import uniffi.rustic_maps.MapOverlayKind

/**
 * Unit cover for the caller-identifier translation: the contract's generated
 * identifiers address each overlay, updates keep that address, removals drop
 * it, and a refused contract call never lets a caller identifier address an
 * overlay the contract did not accept. The replay case proves the bulk list is
 * restored before the addressed overlays, in insertion order.
 */
class OverlayAddressBookTest {
    @Test
    fun anAddRecordsTheGeneratedIdentifierAndAReplacementUpdatesIt() {
        val contract = RecordingOverlayContract()
        val addressBook = OverlayAddressBook()
        val firstOverlay = markerOverlay(0.0)
        val replacementOverlay = markerOverlay(1.0)

        addressBook.add(FIRST_OVERLAY_ID, firstOverlay, contract)
        addressBook.add(FIRST_OVERLAY_ID, replacementOverlay, contract)

        assertEquals(listOf("add overlay-1", "update overlay-1"), contract.calls)
        assertTrue(addressBook.contains(FIRST_OVERLAY_ID))
    }

    @Test
    fun aRefusedAddLeavesTheBookUnchanged() {
        val contract = RecordingOverlayContract()
        val addressBook = OverlayAddressBook()
        contract.refusal = IllegalStateException("invalid overlay")

        val failure = runCatching {
            addressBook.add(FIRST_OVERLAY_ID, markerOverlay(0.0), contract)
        }.exceptionOrNull()

        assertTrue("the refusal must propagate", failure is IllegalStateException)
        assertFalse(
            "a refused add must not leave the identifier tracked",
            addressBook.contains(FIRST_OVERLAY_ID),
        )
    }

    @Test
    fun anUpdateOfAnUnknownCallerIdentifierChangesNothing() {
        val contract = RecordingOverlayContract()
        val addressBook = OverlayAddressBook()

        val updated = addressBook.update(FIRST_OVERLAY_ID, markerOverlay(0.0), contract)

        assertFalse(updated)
        assertTrue(contract.calls.isEmpty())
    }

    @Test
    fun aRemoveForwardsTheGeneratedIdentifierAndAnUnknownIdentifierIsANoOp() {
        val contract = RecordingOverlayContract()
        val addressBook = OverlayAddressBook()
        addressBook.add(FIRST_OVERLAY_ID, markerOverlay(0.0), contract)

        assertTrue(addressBook.remove(FIRST_OVERLAY_ID, contract))
        assertFalse(addressBook.contains(FIRST_OVERLAY_ID))
        assertTrue(addressBook.remove(FIRST_OVERLAY_ID, contract))

        assertEquals(listOf("add overlay-1", "remove overlay-1"), contract.calls)
    }

    @Test
    fun setOverlaysForwardsTheBulkListAndForgetsEveryIdentifier() {
        val contract = RecordingOverlayContract()
        val addressBook = OverlayAddressBook()
        addressBook.add(FIRST_OVERLAY_ID, markerOverlay(0.0), contract)
        val bulkOverlays = listOf(markerOverlay(1.0), markerOverlay(2.0))

        addressBook.setOverlays(bulkOverlays, contract)

        assertFalse(addressBook.contains(FIRST_OVERLAY_ID))
        assertEquals(listOf("add overlay-1", "setOverlays 2"), contract.calls)
    }

    @Test
    fun aRefusedSetOverlaysKeepsTheExistingBookkeeping() {
        val contract = RecordingOverlayContract()
        val addressBook = OverlayAddressBook()
        addressBook.add(FIRST_OVERLAY_ID, markerOverlay(0.0), contract)
        contract.refusal = IllegalStateException("invalid list")

        val failure = runCatching {
            addressBook.setOverlays(listOf(markerOverlay(1.0)), contract)
        }.exceptionOrNull()

        assertTrue(failure is IllegalStateException)
        assertTrue(
            "a refused replacement must keep the identifier tracked",
            addressBook.contains(FIRST_OVERLAY_ID),
        )
    }

    @Test
    fun clearOverlaysForwardsTheClearAndForgetsEveryIdentifier() {
        val contract = RecordingOverlayContract()
        val addressBook = OverlayAddressBook()
        addressBook.add(FIRST_OVERLAY_ID, markerOverlay(0.0), contract)

        addressBook.clearOverlays(contract)

        assertFalse(addressBook.contains(FIRST_OVERLAY_ID))
        assertEquals(listOf("add overlay-1", "clear"), contract.calls)
    }

    @Test
    fun replayRestoresTheBulkListThenTheAddressedOverlaysInOrder() {
        val stagingContract: OverlayContractSink? = null
        val addressBook = OverlayAddressBook()
        val bulkOverlays = listOf(markerOverlay(0.0), markerOverlay(1.0))
        addressBook.setOverlays(bulkOverlays, stagingContract)
        addressBook.add(SECOND_OVERLAY_ID, markerOverlay(2.0), stagingContract)
        addressBook.add(FIRST_OVERLAY_ID, markerOverlay(3.0), stagingContract)

        val contract = RecordingOverlayContract()
        addressBook.replay(contract)

        assertEquals(
            listOf(
                "setOverlays 2",
                "add overlay-1",
                "add overlay-2",
            ),
            contract.calls,
        )
    }

    @Test
    fun aStagedAddIsReplayedWithItsGeneratedIdentifier() {
        val addressBook = OverlayAddressBook()
        addressBook.add(FIRST_OVERLAY_ID, markerOverlay(0.0), sink = null)

        val contract = RecordingOverlayContract()
        addressBook.replay(contract)
        addressBook.add(FIRST_OVERLAY_ID, markerOverlay(1.0), contract)

        assertEquals(listOf("add overlay-1", "update overlay-1"), contract.calls)
    }

    private fun markerOverlay(longitude: Double): MapOverlay = MapOverlay(
        kind = MapOverlayKind.POINT_MARKERS,
        coordinates = null,
        rgbaColor = null,
        widthPixels = null,
        ringCoordinates = null,
        pointMarkerPositions = listOf(
            GeographicCoordinate(latitude = 0.0, longitude = longitude),
        ),
        pointMarkerRadiusPixels = null,
        trafficFlowSegments = null,
    )

    /**
     * A scripted contract: records the calls in order and generates monotonic
     * identifiers, or throws the configured refusal.
     */
    private class RecordingOverlayContract : OverlayContractSink {
        val calls: MutableList<String> = mutableListOf()
        var refusal: Throwable? = null
        private var nextIdentifierIndex = 0

        override fun addOverlay(overlay: MapOverlay): String {
            refuseIfConfigured()
            nextIdentifierIndex += 1
            val identifier = "$OVERLAY_IDENTIFIER_PREFIX$nextIdentifierIndex"
            calls.add("add $identifier")
            return identifier
        }

        override fun updateOverlay(contractIdentifier: String, overlay: MapOverlay) {
            refuseIfConfigured()
            calls.add("update $contractIdentifier")
        }

        override fun removeOverlay(contractIdentifier: String) {
            refuseIfConfigured()
            calls.add("remove $contractIdentifier")
        }

        override fun setOverlays(overlays: List<MapOverlay>) {
            refuseIfConfigured()
            calls.add("setOverlays ${overlays.size}")
        }

        override fun clearOverlays() {
            refuseIfConfigured()
            calls.add("clear")
        }

        private fun refuseIfConfigured() {
            refusal?.let { throw it }
        }
    }

    private companion object {
        const val FIRST_OVERLAY_ID: String = "route"
        const val SECOND_OVERLAY_ID: String = "traffic"
        const val OVERLAY_IDENTIFIER_PREFIX: String = "overlay-"
    }
}
