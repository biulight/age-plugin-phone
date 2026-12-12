package io.github.biulight.phone_identity

// Keep untrusted labels on one line and prevent overrides of surrounding prompt text.
private val displayControls = Regex("[\\p{Cc}\\p{Cf}\\p{Zl}\\p{Zp}]")

internal fun displayHint(value: String): String = displayControls.replace(value, " ").trim()

/** Presentation data only. The plugin updates this under stateLock after taking ownership. */
internal class RuntimeFeedback(private val changed: () -> Unit) {
    data class Result(val transport: String, val outcome: String, val finishedAtUnix: Long)

    var lastRequest: Result? = null
        private set

    fun finishWifi(error: String?, nowUnix: Long) {
        val outcome = when (error) {
            null -> "response_sent"
            "user_cancelled" -> "cancelled"
            "authentication_timeout", "request_expired", "send_timeout" -> "timed_out"
            "wifi_transport_failed" -> "connection_lost"
            "left_foreground" -> "interrupted"
            else -> "failed"
        }
        lastRequest = Result("wifi", outcome, nowUnix)
        changed()
    }

    fun clear() {
        lastRequest = null
        changed()
    }
}
