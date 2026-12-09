//! Unit tests of the home sheet's state machine (docs/ReferenceAppUX.md
//! §1/§4.2): the peek/half/full tap cycle and direct requests, the search
//! view's entry and exit, the back step toward peek, and the grabber's drag
//! accumulation with its inclusive settle threshold and reset rules. Pure
//! Swift; no test composes the screen or reaches the network.

import XCTest

@testable import ReferenceApplication

@MainActor
final class HomeSheetStateTests: XCTestCase {
    func testTheSheetStartsPeekedOnHomeContent() {
        let stateMachine = HomeSheetStateMachine()

        XCTAssertEqual(stateMachine.sheetState, .peek)
        XCTAssertEqual(stateMachine.contentMode, .home)
        XCTAssertEqual(stateMachine.dragAccumulationPixels, 0, accuracy: 0)
    }

    func testAGrabberTapCyclesPeekHalfFullHalf() {
        let stateMachine = HomeSheetStateMachine()

        stateMachine.advanceState()
        XCTAssertEqual(stateMachine.sheetState, .half)

        stateMachine.advanceState()
        XCTAssertEqual(stateMachine.sheetState, .full)

        // Full steps back to half rather than wrapping to peek.
        stateMachine.advanceState()
        XCTAssertEqual(stateMachine.sheetState, .half)
    }

    func testATapNeverChangesTheContentMode() {
        let stateMachine = HomeSheetStateMachine()

        stateMachine.advanceState()

        XCTAssertEqual(stateMachine.contentMode, .home)
    }

    func testARequestedFoldIsAppliedDirectly() {
        let stateMachine = HomeSheetStateMachine()

        stateMachine.requestState(.full)
        XCTAssertEqual(stateMachine.sheetState, .full)

        stateMachine.requestState(.peek)
        XCTAssertEqual(stateMachine.sheetState, .peek)
    }

    func testTheSearchViewOpensAtFullWithSearchContent() {
        let stateMachine = HomeSheetStateMachine()

        stateMachine.openSearch()

        XCTAssertEqual(stateMachine.contentMode, .search)
        XCTAssertEqual(stateMachine.sheetState, .full)
    }

    func testDismissingTheSearchReturnsHomeAtHalf() {
        let stateMachine = HomeSheetStateMachine()
        stateMachine.openSearch()

        stateMachine.dismissSearch()

        XCTAssertEqual(stateMachine.contentMode, .home)
        XCTAssertEqual(stateMachine.sheetState, .half)
    }

    func testBackFromTheSearchReturnsHomeAtHalf() {
        let stateMachine = HomeSheetStateMachine()
        stateMachine.openSearch()

        let collapsed = stateMachine.collapseTowardPeek()

        XCTAssertTrue(collapsed)
        XCTAssertEqual(stateMachine.contentMode, .home)
        XCTAssertEqual(stateMachine.sheetState, .half)
    }

    func testBackFromHalfOrFullCollapsesToPeek() {
        let stateMachine = HomeSheetStateMachine()

        stateMachine.requestState(.half)
        XCTAssertTrue(stateMachine.collapseTowardPeek())
        XCTAssertEqual(stateMachine.sheetState, .peek)

        stateMachine.requestState(.full)
        XCTAssertTrue(stateMachine.collapseTowardPeek())
        XCTAssertEqual(stateMachine.sheetState, .peek)
    }

    func testBackFromAPeekHomeSheetChangesNothing() {
        let stateMachine = HomeSheetStateMachine()

        let collapsed = stateMachine.collapseTowardPeek()

        XCTAssertFalse(collapsed)
        XCTAssertEqual(stateMachine.sheetState, .peek)
        XCTAssertEqual(stateMachine.contentMode, .home)
    }

    func testDragTravelAccumulatesAcrossCallbacks() {
        let stateMachine = HomeSheetStateMachine()

        stateMachine.recordDrag(-20)
        stateMachine.recordDrag(-20)

        XCTAssertEqual(stateMachine.dragAccumulationPixels, -40, accuracy: 0)
        XCTAssertEqual(
            stateMachine.settleDrag(switchDistancePixels: 40),
            .half
        )
    }

    func testDragBelowTheSwitchThresholdChangesNothingAndResets() {
        let stateMachine = HomeSheetStateMachine()
        stateMachine.recordDrag(-39)

        XCTAssertNil(stateMachine.settleDrag(switchDistancePixels: 40))
        XCTAssertEqual(stateMachine.sheetState, .peek)
        XCTAssertEqual(stateMachine.dragAccumulationPixels, 0, accuracy: 0)

        // The discarded travel never carries into the next gesture.
        XCTAssertNil(stateMachine.settleDrag(switchDistancePixels: 40))
        XCTAssertEqual(stateMachine.sheetState, .peek)
    }

    func testADragAtTheNegativeThresholdGrowsOneFold() {
        let stateMachine = HomeSheetStateMachine()
        stateMachine.recordDrag(-40)

        XCTAssertEqual(
            stateMachine.settleDrag(switchDistancePixels: 40),
            .half
        )
    }

    func testADragAtThePositiveThresholdShrinksOneFold() {
        let stateMachine = HomeSheetStateMachine()
        stateMachine.requestState(.half)
        stateMachine.recordDrag(40)

        XCTAssertEqual(
            stateMachine.settleDrag(switchDistancePixels: 40),
            .peek
        )
    }

    func testADragPastTheThresholdStepsTheFoldByOne() {
        let stateMachine = HomeSheetStateMachine()
        stateMachine.recordDrag(-100)

        XCTAssertEqual(
            stateMachine.settleDrag(switchDistancePixels: 40),
            .half
        )

        // The model applies the requested fold before the next gesture.
        stateMachine.requestState(.half)
        stateMachine.recordDrag(-100)
        XCTAssertEqual(
            stateMachine.settleDrag(switchDistancePixels: 40),
            .full
        )
    }

    func testAFullSheetGrowsToItselfAndShrinksToHalf() {
        let stateMachine = HomeSheetStateMachine()
        stateMachine.requestState(.full)

        stateMachine.recordDrag(-80)
        // A grow request at full still resolves to full, so the model
        // refreshes the plan surface even though the fold does not change.
        XCTAssertEqual(
            stateMachine.settleDrag(switchDistancePixels: 40),
            .full
        )

        stateMachine.recordDrag(80)
        XCTAssertEqual(
            stateMachine.settleDrag(switchDistancePixels: 40),
            .half
        )
    }

    func testAPeekSheetShrinksToItselfAndGrowsToHalf() {
        let stateMachine = HomeSheetStateMachine()

        stateMachine.recordDrag(80)
        XCTAssertEqual(
            stateMachine.settleDrag(switchDistancePixels: 40),
            .peek
        )

        stateMachine.recordDrag(-80)
        XCTAssertEqual(
            stateMachine.settleDrag(switchDistancePixels: 40),
            .half
        )
    }

    func testAMixedDirectionDragBelowTheThresholdChangesNothing() {
        let stateMachine = HomeSheetStateMachine()
        stateMachine.recordDrag(-30)
        stateMachine.recordDrag(15)

        XCTAssertNil(stateMachine.settleDrag(switchDistancePixels: 40))
        XCTAssertEqual(stateMachine.sheetState, .peek)
    }

    func testTheAccumulationResetsAfterEverySettle() {
        let stateMachine = HomeSheetStateMachine()
        stateMachine.recordDrag(-80)
        _ = stateMachine.settleDrag(switchDistancePixels: 40)

        XCTAssertEqual(stateMachine.dragAccumulationPixels, 0, accuracy: 0)

        // The next settle starts from empty, so a small travel does nothing.
        stateMachine.recordDrag(-10)
        XCTAssertNil(stateMachine.settleDrag(switchDistancePixels: 40))
    }

    func testDiscardingAnUnfinishedDragClearsTheAccumulation() {
        let stateMachine = HomeSheetStateMachine()
        stateMachine.recordDrag(-80)

        stateMachine.resetDragAccumulation()

        XCTAssertEqual(stateMachine.dragAccumulationPixels, 0, accuracy: 0)
        XCTAssertNil(stateMachine.settleDrag(switchDistancePixels: 40))
        XCTAssertEqual(stateMachine.sheetState, .peek)
    }

    // MARK: The model's fold-to-content mapping and drag seam

    func testTheModelOpensSearchAtFullAndDismissesItToHalf() {
        let model = ReferenceApplicationModel()

        model.openPlanSearch(field: .origin)

        XCTAssertEqual(model.homeSheetState, .full)
        XCTAssertEqual(model.sheetContentMode, .search)
        XCTAssertEqual(model.searchFieldAssignmentTarget, .origin)

        model.dismissPlanSearch()

        XCTAssertEqual(model.homeSheetState, .half)
        XCTAssertEqual(model.sheetContentMode, .home)
    }

    func testTheModelTapCyclesTheFoldAndCarriesSearchAtFull() {
        let model = ReferenceApplicationModel()

        XCTAssertEqual(model.homeSheetState, .peek)
        XCTAssertEqual(model.sheetContentMode, .home)

        model.advanceSheetState()
        XCTAssertEqual(model.homeSheetState, .half)
        XCTAssertEqual(model.sheetContentMode, .home)

        model.advanceSheetState()
        XCTAssertEqual(model.homeSheetState, .full)
        XCTAssertEqual(model.sheetContentMode, .search)

        model.advanceSheetState()
        XCTAssertEqual(model.homeSheetState, .half)
        XCTAssertEqual(model.sheetContentMode, .home)
    }

    func testTheModelSettlesADragAtTheInclusiveThresholdAndResets() {
        let model = ReferenceApplicationModel()

        model.recordGrabberDrag(-23)
        model.settleGrabberDrag(switchDistancePixels: 24)
        XCTAssertEqual(model.homeSheetState, .peek)

        model.recordGrabberDrag(-24)
        model.settleGrabberDrag(switchDistancePixels: 24)
        XCTAssertEqual(model.homeSheetState, .half)

        model.recordGrabberDrag(-24)
        model.settleGrabberDrag(switchDistancePixels: 24)
        XCTAssertEqual(model.homeSheetState, .full)
        XCTAssertEqual(model.sheetContentMode, .search)
    }
}
