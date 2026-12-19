package io.github.biulight.phone_identity

// The native view owns the layout. Only its exact, unmodified presentation
// can be converted back into input for the canonical session verifier.
internal class PairingPresentation(fingerprint: String, private val startedMs: Long) {
    init {
        require(fingerprint.length == 64 && fingerprint.all { it in '0'..'9' || it in 'a'..'f' })
    }

    val grouped = fingerprint.chunked(16).joinToString("\n") { it.chunked(4).joinToString(" ") }

    fun remainingSeconds(nowMs: Long): Long {
        if (nowMs < startedMs || nowMs - startedMs >= TIMEOUT_MS) return 0
        return (TIMEOUT_MS - (nowMs - startedMs) + 999) / 1000
    }

    fun readDisplayed(text: String): String? =
        if (text == grouped) text.replace(" ", "").replace("\n", "") else null

    companion object {
        private const val TIMEOUT_MS = 300_000L
    }
}
