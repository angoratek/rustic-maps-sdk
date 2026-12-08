package com.rusticmaps.sdk.referenceapplication

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * Unit tests of the launch-intent runtime credential decision: the credential
 * is applied only when the intent also names an explicit provider key, and an
 * absent or blank key never falls back to a provider the registry happens to
 * declare available. Pure Kotlin; the synthetic values never reach a build, a
 * fixture, a log or a network.
 */
class RuntimeCredentialInjectionTest {
    /** A placeholder credential; never a real provider credential. */
    private val syntheticCredential = "unit-test-only-credential"

    /** A placeholder provider key; not a real registry entry. */
    private val explicitProviderKey = "explicit-provider"

    /** Records the pair the public registration path would receive. */
    private class RecordingApplication {
        val applied = mutableListOf<RuntimeInjectedCredential>()

        fun apply(providerKey: String, credential: String) {
            applied += RuntimeInjectedCredential(
                providerKey = providerKey,
                credential = credential,
            )
        }
    }

    @Test
    fun `a credential without an explicit provider key applies nothing`() {
        val application = RecordingApplication()

        val applied = RuntimeCredentialInjection.applyFromIntent(
            providerKey = null,
            credential = syntheticCredential,
            apply = application::apply,
        )

        assertFalse("a credential alone must not choose a provider", applied)
        assertTrue("no provider may receive the credential", application.applied.isEmpty())
    }

    @Test
    fun `a blank provider key is treated as absent`() {
        val application = RecordingApplication()

        val emptyKeyApplied = RuntimeCredentialInjection.applyFromIntent(
            providerKey = "",
            credential = syntheticCredential,
            apply = application::apply,
        )
        val blankKeyApplied = RuntimeCredentialInjection.applyFromIntent(
            providerKey = "   ",
            credential = syntheticCredential,
            apply = application::apply,
        )

        assertFalse("an empty key must not fall back", emptyKeyApplied)
        assertFalse("a whitespace key must not fall back", blankKeyApplied)
        assertTrue("no provider may receive the credential", application.applied.isEmpty())
    }

    @Test
    fun `a blank credential applies nothing even with an explicit key`() {
        val application = RecordingApplication()

        val missingCredentialApplied = RuntimeCredentialInjection.applyFromIntent(
            providerKey = explicitProviderKey,
            credential = null,
            apply = application::apply,
        )
        val blankCredentialApplied = RuntimeCredentialInjection.applyFromIntent(
            providerKey = explicitProviderKey,
            credential = "   ",
            apply = application::apply,
        )

        assertFalse(missingCredentialApplied)
        assertFalse(blankCredentialApplied)
        assertTrue(application.applied.isEmpty())
    }

    @Test
    fun `an explicit provider key applies the credential`() {
        val application = RecordingApplication()

        val applied = RuntimeCredentialInjection.applyFromIntent(
            providerKey = explicitProviderKey,
            credential = syntheticCredential,
            apply = application::apply,
        )

        assertTrue(applied)
        assertEquals(
            listOf(
                RuntimeInjectedCredential(
                    providerKey = explicitProviderKey,
                    credential = syntheticCredential,
                ),
            ),
            application.applied,
        )
    }
}
