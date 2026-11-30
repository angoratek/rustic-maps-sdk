package com.rusticmaps.sdk

import uniffi.rustic_maps.MapOverlay

/**
 * The seam between the wrapper's caller-addressed overlay API and the
 * contract's generated-identifier overlay members.
 *
 * An implementation forwards each call to the native view's `add_overlay`,
 * `update_overlay`, `remove_overlay`, `set_overlays` and `clear_overlays`.
 * A descriptor the contract refuses throws the contract's failure.
 */
internal interface OverlayContractSink {
    /** Adds one overlay and answers the contract's generated identifier. */
    fun addOverlay(overlay: MapOverlay): String

    /** Replaces the overlay the contract identifier addresses. */
    fun updateOverlay(contractIdentifier: String, overlay: MapOverlay)

    /** Removes the overlay the contract identifier addresses. */
    fun removeOverlay(contractIdentifier: String)

    /** Replaces the whole drawn list, dropping the contract's addressing. */
    fun setOverlays(overlays: List<MapOverlay>)

    /** Clears the whole drawn list. */
    fun clearOverlays()
}

/**
 * Maps the wrapper's caller-supplied overlay identifiers onto the identifiers
 * the contract generates.
 *
 * The contract owns the drawn list, its draw order, identifier generation and
 * the refusal rules; this book remembers only which contract identifier a
 * caller identifier addresses, and the overlays the wrapper asked for so it can
 * replay them onto a freshly built native view. A native view is rebuilt when
 * the host swaps the SDK, and the new contract starts empty, so [replay] first
 * replaces the bulk list and then adds each caller-addressed overlay in
 * insertion order.
 *
 * [sink] is null while no native view exists. Operations staged in that state
 * record the requested overlays only; the next [replay] hands them to the
 * contract. A contract refusal throws and leaves the book unchanged, so a
 * caller identifier never addresses an overlay the contract refused.
 */
internal class OverlayAddressBook {
    private class TrackedOverlay(
        var overlay: MapOverlay,
        var contractIdentifier: String?,
    )

    private val trackedOverlays: LinkedHashMap<String, TrackedOverlay> = LinkedHashMap()
    private var bulkOverlays: List<MapOverlay> = emptyList()

    /** Whether [callerIdentifier] currently addresses an overlay. */
    fun contains(callerIdentifier: String): Boolean =
        trackedOverlays.containsKey(callerIdentifier)

    /**
     * Adds or replaces the overlay under [callerIdentifier].
     *
     * A known identifier replaces its overlay in the contract, keeping its draw
     * position; a new one is appended and its generated identifier recorded.
     * With no [sink] the overlay is staged for the next replay.
     */
    fun add(callerIdentifier: String, overlay: MapOverlay, sink: OverlayContractSink?) {
        val existing = trackedOverlays[callerIdentifier]
        if (sink == null) {
            if (existing == null) {
                trackedOverlays[callerIdentifier] = TrackedOverlay(overlay, null)
            } else {
                existing.overlay = overlay
            }
            return
        }
        val resolvedIdentifier = resolveAddressedOverlay(existing, overlay, sink)
        if (existing == null) {
            trackedOverlays[callerIdentifier] = TrackedOverlay(overlay, resolvedIdentifier)
        } else {
            existing.overlay = overlay
            existing.contractIdentifier = resolvedIdentifier
        }
    }

    /**
     * Replaces the overlay under a known [callerIdentifier] and answers whether
     * it was tracked. An untracked identifier changes nothing and answers
     * false. With no [sink] the replacement is staged for the next replay.
     */
    fun update(callerIdentifier: String, overlay: MapOverlay, sink: OverlayContractSink?): Boolean {
        val existing = trackedOverlays[callerIdentifier] ?: return false
        if (sink == null) {
            existing.overlay = overlay
            return true
        }
        existing.contractIdentifier = resolveAddressedOverlay(existing, overlay, sink)
        existing.overlay = overlay
        return true
    }

    /**
     * Removes the overlay under [callerIdentifier] and answers whether the
     * identifier was tracked. An untracked identifier is a no-op that answers
     * true, matching the wrapper's remove semantics.
     */
    fun remove(callerIdentifier: String, sink: OverlayContractSink?): Boolean {
        val existing = trackedOverlays[callerIdentifier] ?: return true
        val contractIdentifier = existing.contractIdentifier
        if (sink != null && contractIdentifier != null) {
            sink.removeOverlay(contractIdentifier)
        }
        trackedOverlays.remove(callerIdentifier)
        return true
    }

    /**
     * Replaces the whole drawn list through the contract and forgets every
     * caller identifier, because the contract drops its addressing.
     */
    fun setOverlays(overlays: List<MapOverlay>, sink: OverlayContractSink?) {
        sink?.setOverlays(overlays)
        bulkOverlays = overlays
        trackedOverlays.clear()
    }

    /** Clears the whole drawn list through the contract and forgets every identifier. */
    fun clearOverlays(sink: OverlayContractSink?) {
        sink?.clearOverlays()
        bulkOverlays = emptyList()
        trackedOverlays.clear()
    }

    /**
     * Replays the tracked state onto a freshly built native view, replacing the
     * bulk list first and then adding each caller-addressed overlay in insertion
     * order. The regenerated contract identifiers replace the previous ones.
     */
    fun replay(sink: OverlayContractSink) {
        for (trackedOverlay in trackedOverlays.values) {
            trackedOverlay.contractIdentifier = null
        }
        if (bulkOverlays.isNotEmpty()) {
            sink.setOverlays(bulkOverlays)
        }
        for (trackedOverlay in trackedOverlays.values) {
            trackedOverlay.contractIdentifier = sink.addOverlay(trackedOverlay.overlay)
        }
    }

    /**
     * Sends the overlay to the contract and answers the identifier that
     * addresses it afterwards. A tracked contract identifier updates in place;
     * a missing one (a staged overlay, or one whose replay was refused) is
     * added so the caller identifier starts addressing it.
     */
    private fun resolveAddressedOverlay(
        existing: TrackedOverlay?,
        overlay: MapOverlay,
        sink: OverlayContractSink,
    ): String {
        val contractIdentifier = existing?.contractIdentifier
        if (contractIdentifier == null) {
            return sink.addOverlay(overlay)
        }
        sink.updateOverlay(contractIdentifier, overlay)
        return contractIdentifier
    }
}
