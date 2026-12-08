package com.rusticmaps.sdk.referenceapplication

/**
 * The credential a launch intent asks the application to apply, with the
 * explicit provider key it belongs to.
 *
 * @property providerKey the non-blank provider key the intent named.
 * @property credential the non-blank credential value the intent supplied.
 */
data class RuntimeInjectedCredential(
    val providerKey: String,
    val credential: String,
)

/**
 * Resolves the automation credential a launch intent supplies (§6.5's
 * runtime path).
 *
 * The provider key must be explicit. An absent or blank key resolves to null
 * and the credential is not applied; the registry's availability is never
 * consulted, so a single available provider cannot become a default target
 * (never a vendor guess, never an availability-derived default). The
 * credential itself must also be non-blank. The value is never persisted or
 * logged by this decision.
 */
object RuntimeCredentialInjection {
    /**
     * The credential and provider key the intent asks to apply, or null when
     * either is absent or blank.
     *
     * @param providerKey the raw `providerKey` launch-intent extra.
     * @param credential the raw `providerApiKey` launch-intent extra.
     * @return the explicit pair to apply, or null when nothing may be applied.
     */
    private fun resolve(
        providerKey: String?,
        credential: String?,
    ): RuntimeInjectedCredential? {
        val resolvedCredential = credential?.takeIf { value -> value.isNotBlank() }
            ?: return null
        val resolvedProviderKey = providerKey?.takeIf { value -> value.isNotBlank() }
            ?: return null
        return RuntimeInjectedCredential(
            providerKey = resolvedProviderKey,
            credential = resolvedCredential,
        )
    }

    /**
     * Resolves the launch-intent pair and hands it to [apply].
     *
     * @param providerKey the raw `providerKey` launch-intent extra.
     * @param credential the raw `providerApiKey` launch-intent extra.
     * @param apply the public registration path the resolved pair runs
     *   through. It is not called when no explicit pair resolves.
     * @return true when [apply] received a pair, false when nothing may be
     *   applied.
     */
    fun applyFromIntent(
        providerKey: String?,
        credential: String?,
        apply: (providerKey: String, credential: String) -> Unit,
    ): Boolean {
        val resolved = resolve(providerKey, credential) ?: return false
        apply(resolved.providerKey, resolved.credential)
        return true
    }
}
