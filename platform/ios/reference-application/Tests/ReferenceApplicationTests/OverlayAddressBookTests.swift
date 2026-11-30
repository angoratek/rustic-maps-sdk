// The caller-identifier translation: the contract's generated identifiers
// address each overlay, updates keep that address, removals drop it, and a
// refused contract call never lets a caller identifier address an overlay the
// contract did not accept. The replay case proves the bulk list is restored
// before the addressed overlays, in insertion order.

import RusticMapsSDK
import XCTest

@testable import MapNativeCoreUI

final class OverlayAddressBookTests: XCTestCase {
    func testAnAddRecordsTheGeneratedIdentifierAndAReplacementUpdatesIt() throws {
        let contract = RecordingOverlayContract()
        let addressBook = OverlayAddressBook()

        try addressBook.add(
            callerIdentifier: "route",
            overlay: markerOverlay(longitude: 0),
            sink: contract
        )
        try addressBook.add(
            callerIdentifier: "route",
            overlay: markerOverlay(longitude: 1),
            sink: contract
        )

        XCTAssertEqual(contract.calls, ["add overlay-1", "update overlay-1"])
        XCTAssertTrue(addressBook.contains("route"))
    }

    func testARefusedAddLeavesTheBookUnchanged() {
        let contract = RecordingOverlayContract()
        let addressBook = OverlayAddressBook()
        contract.refusal = TestFailure()

        XCTAssertThrowsError(
            try addressBook.add(
                callerIdentifier: "route",
                overlay: markerOverlay(longitude: 0),
                sink: contract
            )
        )
        XCTAssertFalse(
            addressBook.contains("route"),
            "a refused add must not leave the identifier tracked"
        )
    }

    func testAnUpdateOfAnUnknownCallerIdentifierChangesNothing() throws {
        let contract = RecordingOverlayContract()
        let addressBook = OverlayAddressBook()

        let updated = try addressBook.update(
            callerIdentifier: "route",
            overlay: markerOverlay(longitude: 0),
            sink: contract
        )

        XCTAssertFalse(updated)
        XCTAssertTrue(contract.calls.isEmpty)
    }

    func testARemoveForwardsTheGeneratedIdentifierAndAnUnknownIdentifierIsANoOp() throws {
        let contract = RecordingOverlayContract()
        let addressBook = OverlayAddressBook()
        try addressBook.add(
            callerIdentifier: "route",
            overlay: markerOverlay(longitude: 0),
            sink: contract
        )

        XCTAssertTrue(addressBook.remove(callerIdentifier: "route", sink: contract))
        XCTAssertFalse(addressBook.contains("route"))
        XCTAssertTrue(
            addressBook.remove(callerIdentifier: "route", sink: contract),
            "an unknown identifier is a no-op that answers true"
        )

        XCTAssertEqual(contract.calls, ["add overlay-1", "remove overlay-1"])
    }

    func testSetOverlaysForwardsTheBulkListAndForgetsEveryIdentifier() throws {
        let contract = RecordingOverlayContract()
        let addressBook = OverlayAddressBook()
        try addressBook.add(
            callerIdentifier: "route",
            overlay: markerOverlay(longitude: 0),
            sink: contract
        )

        try addressBook.setOverlays(
            [markerOverlay(longitude: 1), markerOverlay(longitude: 2)],
            sink: contract
        )

        XCTAssertFalse(addressBook.contains("route"))
        XCTAssertEqual(contract.calls, ["add overlay-1", "setOverlays 2"])
    }

    func testARefusedSetOverlaysKeepsTheExistingBookkeeping() throws {
        let contract = RecordingOverlayContract()
        let addressBook = OverlayAddressBook()
        try addressBook.add(
            callerIdentifier: "route",
            overlay: markerOverlay(longitude: 0),
            sink: contract
        )
        contract.refusal = TestFailure()

        XCTAssertThrowsError(
            try addressBook.setOverlays([markerOverlay(longitude: 1)], sink: contract)
        )
        XCTAssertTrue(
            addressBook.contains("route"),
            "a refused replacement must keep the identifier tracked"
        )
    }

    func testClearOverlaysForwardsTheClearAndForgetsEveryIdentifier() throws {
        let contract = RecordingOverlayContract()
        let addressBook = OverlayAddressBook()
        try addressBook.add(
            callerIdentifier: "route",
            overlay: markerOverlay(longitude: 0),
            sink: contract
        )

        addressBook.clearOverlays(sink: contract)

        XCTAssertFalse(addressBook.contains("route"))
        XCTAssertEqual(contract.calls, ["add overlay-1", "clear"])
    }

    func testReplayRestoresTheBulkListThenTheAddressedOverlaysInOrder() throws {
        let addressBook = OverlayAddressBook()
        try addressBook.setOverlays(
            [markerOverlay(longitude: 0), markerOverlay(longitude: 1)],
            sink: nil
        )
        try addressBook.add(
            callerIdentifier: "traffic",
            overlay: markerOverlay(longitude: 2),
            sink: nil
        )
        try addressBook.add(
            callerIdentifier: "route",
            overlay: markerOverlay(longitude: 3),
            sink: nil
        )

        let contract = RecordingOverlayContract()
        try addressBook.replay(sink: contract)

        XCTAssertEqual(
            contract.calls,
            ["setOverlays 2", "add overlay-1", "add overlay-2"]
        )
    }

    func testAStagedAddIsReplayedWithItsGeneratedIdentifier() throws {
        let addressBook = OverlayAddressBook()
        try addressBook.add(
            callerIdentifier: "route",
            overlay: markerOverlay(longitude: 0),
            sink: nil
        )

        let contract = RecordingOverlayContract()
        try addressBook.replay(sink: contract)
        try addressBook.add(
            callerIdentifier: "route",
            overlay: markerOverlay(longitude: 1),
            sink: contract
        )

        XCTAssertEqual(contract.calls, ["add overlay-1", "update overlay-1"])
    }

    private func markerOverlay(longitude: Double) -> MapOverlay {
        MapOverlay(
            kind: .pointMarkers,
            coordinates: nil,
            rgbaColor: nil,
            widthPixels: nil,
            ringCoordinates: nil,
            pointMarkerPositions: [
                GeographicCoordinate(latitude: 0, longitude: longitude),
            ],
            pointMarkerRadiusPixels: nil,
            trafficFlowSegments: nil
        )
    }
}

/// The failure a scripted contract throws.
private struct TestFailure: Error {}

/// A scripted contract: records the calls in order and generates monotonic
/// identifiers, or throws the configured refusal.
private final class RecordingOverlayContract: OverlayContractSink {
    private(set) var calls: [String] = []
    var refusal: Error?
    private var nextIdentifierIndex = 0

    func addOverlay(_ overlay: MapOverlay) throws -> String {
        try refuseIfConfigured()
        nextIdentifierIndex += 1
        let identifier = "overlay-\(nextIdentifierIndex)"
        calls.append("add \(identifier)")
        return identifier
    }

    func updateOverlay(contractIdentifier: String, overlay: MapOverlay) throws {
        try refuseIfConfigured()
        calls.append("update \(contractIdentifier)")
    }

    func removeOverlay(contractIdentifier: String) {
        calls.append("remove \(contractIdentifier)")
    }
    func setOverlays(_ overlays: [MapOverlay]) throws {
        try refuseIfConfigured()
        calls.append("setOverlays \(overlays.count)")
    }

    func clearOverlays() {
        calls.append("clear")
    }

    private func refuseIfConfigured() throws {
        if let refusal {
            throw refusal
        }
    }
}
