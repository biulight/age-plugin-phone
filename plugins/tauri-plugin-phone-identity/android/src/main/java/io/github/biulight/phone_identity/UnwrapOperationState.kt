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

/** Anchor the verified request's inclusive expiry before prompting.
 * A forward clock correction can shorten it. No handoff or subsequent rollback can restore time.
 */
internal class SignedRequestDeadline(
    private val expiresAtUnix: Long,
    nowMillis: Long,
    elapsedMs: Long,
) {
    // ProtocolBounds has already limited the signed lifetime to 300 seconds plus the final second.
    private var endElapsedMs = elapsedMs + unwrapTimeoutMillis(expiresAtUnix, nowMillis, 301_000L)

    @Synchronized
    fun remaining(nowMillis: Long, elapsedMs: Long): Long {
        if (elapsedMs >= endElapsedMs) return 0
        val budget = endElapsedMs - elapsedMs
        val left = unwrapTimeoutMillis(expiresAtUnix, nowMillis, budget)
        endElapsedMs = elapsedMs + left
        return left
    }
}

/** Stage limits are independent. A tie goes to signed expiry even if the main queue runs late. */
internal class UnwrapDeadline(
    private val signed: SignedRequestDeadline,
    nowMillis: Long,
    private val startedElapsedMs: Long,
    limit: Long,
    private val stageTimeout: String,
) {
    private val signedBudget = signed.remaining(nowMillis, startedElapsedMs)
    val timeoutMillis = minOf(signedBudget, limit)
    val deadlineUnixMs = nowMillis + timeoutMillis
    val timeoutReason = if (signedBudget <= limit) "request_expired" else stageTimeout

    fun elapsedReason(nowMillis: Long, elapsedMs: Long): String? = when {
        elapsedMs - startedElapsedMs >= timeoutMillis -> timeoutReason
        signed.remaining(nowMillis, elapsedMs) == 0L -> "request_expired"
        else -> null
    }

    fun failureReason(reason: String, nowMillis: Long, elapsedMs: Long): String =
        if (reason == stageTimeout) elapsedReason(nowMillis, elapsedMs) ?: reason else reason
}
