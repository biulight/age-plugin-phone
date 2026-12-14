package io.github.biulight.phone_identity

// Keep untrusted labels on one line and prevent overrides of surrounding prompt text.
private val displayControls = Regex("[\\p{Cc}\\p{Cf}\\p{Zl}\\p{Zp}]")

internal fun displayHint(value: String): String = displayControls.replace(value, " ").trim()

internal enum class RequestTransport(val wireName: String) { WIFI("wifi"), USB("usb"), QR("qr") }

/** Presentation data only. The plugin updates this under stateLock after taking ownership. */
internal class RuntimeFeedback(private val changed: () -> Unit) {
    data class Current(
        val transport: RequestTransport,
        val desktopLabel: String,
        val requestFingerprint: String,
        val phase: String,
        val deadlineUnixMs: Long,
    )

    data class Result(val transport: String, val outcome: String, val finishedAtUnix: Long)

    var lastRequest: Result? = null
        private set

    fun finish(transport: RequestTransport, error: String?, nowUnix: Long = System.currentTimeMillis() / 1_000) {
        val outcome = when (error) {
            null -> if (transport == RequestTransport.QR) "response_displayed" else "response_sent"
            "user_cancelled" -> "cancelled"
            "authentication_timeout" -> "timed_out"
            "send_timeout" -> "send_timed_out"
            "request_expired", "response_timeout" -> "request_expired"
            "wifi_transport_failed", "usb_transport_failed" -> "connection_lost"
            "left_foreground" -> "interrupted"
            else -> "failed"
        }
        lastRequest = Result(transport.wireName, outcome, nowUnix)
        changed()
    }

    fun clear() {
        lastRequest = null
        changed()
    }
}
