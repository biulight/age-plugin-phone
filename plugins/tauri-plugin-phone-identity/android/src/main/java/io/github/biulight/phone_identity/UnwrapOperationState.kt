package io.github.biulight.phone_identity

import java.util.UUID

/** Ownership only; every call is protected by the plugin's stateLock. No authorization is stored. */
internal class UnwrapOperationState<T>(private val tokenOf: (T) -> UUID) {
    var wifiToken: UUID? = null
    var pending: T? = null
    var response: T? = null
        private set

    fun publishWifi(token: UUID, value: T, queuePrompt: () -> Unit): Boolean {
        if (wifiToken != token || pending != null || response != null) return false
        // The worker owns cleanup and re-arming until the watcher and UI handoff succeed.
        queuePrompt()
        wifiToken = null
        pending = value
        return true
    }

    fun isActive(token: UUID): Boolean = pending?.let(tokenOf) == token

    fun takePending(token: UUID): T? =
        pending?.takeIf { tokenOf(it) == token }?.also { pending = null }

    fun beginResponse(token: UUID): T? {
        if (response != null) return null
        return takePending(token)?.also { response = it }
    }

    fun takeResponse(token: UUID): T? =
        response?.takeIf { tokenOf(it) == token }?.also { response = null }

    fun cancelMatching(matches: (T) -> Boolean): T? {
        val owned = pending?.takeIf(matches) ?: response?.takeIf(matches) ?: return null
        if (pending === owned) pending = null
        if (response === owned) response = null
        return owned
    }
}

/** The signed expiry includes the entire final Unix second. */
internal fun unwrapTimeoutMillis(expiresAtUnix: Long, nowMillis: Long, limit: Long): Long {
    if (nowMillis < 0 || expiresAtUnix < nowMillis / 1_000) return 0
    val seconds = expiresAtUnix - nowMillis / 1_000
    if (seconds > limit / 1_000) return limit
    return minOf(limit, (seconds + 1) * 1_000 - nowMillis % 1_000)
}

/** A wall-clock adjustment must never extend the original QR display budget. */
internal class QrResponseDeadline(
    private val deadlineUnixMs: Long,
    nowUnixMs: Long,
    elapsedMs: Long,
) {
    private val elapsedDeadline = elapsedMs + (deadlineUnixMs - nowUnixMs).coerceIn(0L, 300_000L)

    fun remaining(nowUnixMs: Long, elapsedMs: Long): Long =
        minOf(deadlineUnixMs - nowUnixMs, elapsedDeadline - elapsedMs).coerceAtLeast(0L)
}
