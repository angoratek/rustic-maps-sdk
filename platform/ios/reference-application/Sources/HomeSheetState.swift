//! The home sheet's state machine (docs/ReferenceAppUX.md §1/§4.2): the
//! sheet's peek/half/full fold, whether it carries the home content or the
//! search view, and the grabber's drag accumulation and settle threshold.
//!
//! `ReferenceApplicationModel` owns one instance and mirrors `sheetState`
//! and `contentMode` into `@Published` state after every transition, so the
//! SwiftUI sheet recomposes while this class stays pure Swift: it imports no
//! SwiftUI type and runs in an XCTest case. The fold and the content mode
//! last for the session only; the drag accumulation is remembered just until
//! the gesture settles or the grabber leaves the sheet.

import CoreGraphics

/// Which content the sheet carries: the home content or the search view.
enum SheetContentMode: Equatable {
    /// The peek and half content (the destination entry, the working rows).
    case home
    /// The plan search view (§4.2: the full sheet's scrolled content).
    case search
}

/// The home sheet's state machine: the fold, the content mode and the
/// grabber's drag accumulation.
///
/// The class is the single owner of every home-sheet transition. The model
/// forwards its published fold assignments into it, and its public methods
/// mirror the state machine's seam so the SwiftUI view only forwards the
/// grabber's tap, drag and settle input.
final class HomeSheetStateMachine {
    /// The sheet's current fold: peek, half or full.
    private(set) var sheetState: ReferenceAppUXSheetState = .peek

    /// Which content the sheet carries: the home content or the search view.
    private(set) var contentMode: SheetContentMode = .home

    /// The vertical travel the grabber has accumulated in an in-flight drag,
    /// in screen points. A negative value is travel toward the top edge
    /// (grow); a positive value is travel toward the bottom edge (shrink).
    private(set) var dragAccumulationPixels: CGFloat = 0

    /// The grabber's tap: cycle the fold peek → half → full → half. The full
    /// fold steps back to half rather than wrapping to peek, so a tap never
    /// collapses the sheet in one gesture.
    func advanceState() {
        switch sheetState {
        case .peek:
            sheetState = .half
        case .half:
            sheetState = .full
        case .full:
            sheetState = .half
        }
    }

    /// Requests a fold directly (a drag settle or the model's own call).
    func requestState(_ requestedSheetState: ReferenceAppUXSheetState) {
        sheetState = requestedSheetState
    }

    /// The search view's entry (§4.2): the sheet carries search content at
    /// the full fold, so the search field and its results have the whole
    /// sheet.
    func openSearch() {
        contentMode = .search
        sheetState = .full
    }

    /// Returns from the search view to the home content at the half fold.
    func dismissSearch() {
        contentMode = .home
        sheetState = .half
    }

    /// The platform back affordance's sheet step (§4.2): the search view
    /// returns to the home content at the half fold, and a grown home sheet
    /// steps down to peek. A peek home sheet is left untouched.
    ///
    /// - Returns: whether this step changed the sheet state.
    func collapseTowardPeek() -> Bool {
        if contentMode == .search {
            dismissSearch()
            return true
        }
        if sheetState != .peek {
            requestState(.peek)
            return true
        }
        return false
    }

    /// Adds one drag callback's vertical travel to the in-flight
    /// accumulation. The value is signed: a negative `dragDistancePixels`
    /// grows the sheet, a positive one shrinks it.
    func recordDrag(_ dragDistancePixels: CGFloat) {
        dragAccumulationPixels += dragDistancePixels
    }

    /// Settles the in-flight grabber drag against `switchDistancePixels`: a
    /// negative travel of at least that distance requests the next fold up,
    /// a positive travel of at least that distance requests the next fold
    /// down, and shorter travel changes nothing. The threshold is inclusive
    /// and the accumulation resets on every settle, so a below-threshold drag
    /// never carries into the next one.
    ///
    /// - Returns: the fold the settle requests, or nil when the travel stayed
    ///   below the threshold and no transition follows.
    func settleDrag(
        switchDistancePixels: CGFloat
    ) -> ReferenceAppUXSheetState? {
        let accumulatedPixels = dragAccumulationPixels
        dragAccumulationPixels = 0
        if accumulatedPixels <= -switchDistancePixels {
            return stateAfterGrabberStep(grow: true)
        }
        if accumulatedPixels >= switchDistancePixels {
            return stateAfterGrabberStep(grow: false)
        }
        return nil
    }

    /// Discards an unfinished drag's travel, for a grabber that leaves the
    /// sheet before its gesture settles.
    func resetDragAccumulation() {
        dragAccumulationPixels = 0
    }

    /// The fold one grabber step requests in `grow`'s direction, mirroring
    /// the gesture's one-step rule: peek grows to half, half grows to full,
    /// full holds at full; full shrinks to half, half shrinks to peek, and
    /// peek holds at peek.
    private func stateAfterGrabberStep(
        grow: Bool
    ) -> ReferenceAppUXSheetState {
        switch sheetState {
        case .peek:
            return grow ? .half : .peek
        case .half:
            return grow ? .full : .peek
        case .full:
            return grow ? .full : .half
        }
    }
}
