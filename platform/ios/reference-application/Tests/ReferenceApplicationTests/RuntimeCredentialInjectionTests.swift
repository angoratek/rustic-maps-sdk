//! The launch-environment credential injection's decision: a runtime
//! credential is applied only when the same environment names an explicit
//! provider key. The registry's availability is never consulted, so the
//! session stays keyless when the key is absent or blank. Every case uses a
//! synthetic placeholder and never reaches the network or supplies a real
//! provider credential.

import MapNativeCoreUI
import RusticMapsSDK
import XCTest

@testable import ReferenceApplication

@MainActor
final class RuntimeCredentialInjectionTests: XCTestCase {

    /// A placeholder credential. It is not a provider credential and never
    /// reaches a build, a fixture or a network.
    private static let syntheticCredential = "unit-test-only-credential"

    /// The registry's credentialed providers available on iOS, in registry
    /// order. The injection must never derive its target from this list.
    private func availableProviderKeys(
        in model: ReferenceApplicationModel
    ) -> [String] {
        model.providerCredentialDescriptors
            .filter { descriptor in descriptor.registrationAvailable.ios }
            .map { descriptor in descriptor.providerKey }
    }

    /// Starts a model from the shared artifacts and refuses to reason about
    /// the injection when a restored credential already changed the session.
    private func keylessStartedModel() async throws -> ReferenceApplicationModel {
        let model = ReferenceApplicationModel()
        await model.startApplication()
        try XCTSkipIf(
            model.hasAppliedProviderCredential,
            "a restored credential would mask the injection decision"
        )
        return model
    }

    /// A credential without an explicit provider key applies nothing,
    /// whatever the registry declares available: availability is never a
    /// default. The shared registry currently declares several credentialed
    /// providers for iOS, and the case asserts that every one of them stays
    /// uncredentialed; the removed shortcut means a single available provider
    /// receives the same treatment.
    func testACredentialWithoutAnExplicitProviderKeyIsNotApplied() async throws {
        let model = try await keylessStartedModel()
        let providerKeys = availableProviderKeys(in: model)
        XCTAssertFalse(
            providerKeys.isEmpty,
            "the registry must declare a credentialed provider for iOS"
        )

        model.applyRuntimeInjectedCredentialIfPresent(
            environment: [
                ReferenceApplicationConfiguration.runtimeCredentialEnvironmentKey:
                    Self.syntheticCredential
            ]
        )

        XCTAssertFalse(
            model.hasAppliedProviderCredential,
            "a credential without an explicit provider key must not be applied"
        )
        for providerKey in providerKeys {
            XCTAssertNotEqual(
                model.providerCredentialStatus(forProviderKey: providerKey),
                .applied,
                "\(providerKey) must not receive the credential without an explicit key"
            )
        }
    }

    /// A blank provider key is absent, not a default: the credential is not
    /// applied and no provider reports a change.
    func testABlankProviderKeyIsTreatedAsAbsent() async throws {
        let model = try await keylessStartedModel()
        let providerKeys = availableProviderKeys(in: model)

        model.applyRuntimeInjectedCredentialIfPresent(
            environment: [
                ReferenceApplicationConfiguration.runtimeCredentialEnvironmentKey:
                    Self.syntheticCredential,
                ReferenceApplicationConfiguration.runtimeProviderKeyEnvironmentKey:
                    "",
            ]
        )

        XCTAssertFalse(
            model.hasAppliedProviderCredential,
            "a blank provider key must not fall back to an available provider"
        )
        for providerKey in providerKeys {
            XCTAssertNotEqual(
                model.providerCredentialStatus(forProviderKey: providerKey),
                .applied
            )
        }
    }

    /// An explicit provider key still applies the credential through the
    /// public registration path.
    func testAnExplicitProviderKeyAppliesTheCredential() async throws {
        let model = try await keylessStartedModel()
        let providerKey = try XCTUnwrap(
            availableProviderKeys(in: model).first,
            "the registry must declare a credentialed provider for iOS"
        )

        model.applyRuntimeInjectedCredentialIfPresent(
            environment: [
                ReferenceApplicationConfiguration.runtimeCredentialEnvironmentKey:
                    Self.syntheticCredential,
                ReferenceApplicationConfiguration.runtimeProviderKeyEnvironmentKey:
                    providerKey,
            ]
        )

        XCTAssertTrue(
            model.hasAppliedProviderCredential,
            "an explicit provider key must apply the credential"
        )
        XCTAssertEqual(
            model.providerCredentialStatus(forProviderKey: providerKey),
            .applied
        )
    }
}
