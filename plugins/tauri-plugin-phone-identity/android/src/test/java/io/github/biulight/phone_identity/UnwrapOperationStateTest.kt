package io.github.biulight.phone_identity

import java.util.UUID
import org.junit.Assert.*
import org.junit.Test

class UnwrapOperationStateTest {
    private data class Pending(val token: UUID = UUID.randomUUID(), val wifi: Boolean = true)

    @Test
    fun cancelledWorkerCannotPublishOverNewGeneration() {
        val state = UnwrapOperationState<Pending> { it.token }
        val oldWorker = UUID.randomUUID()
        state.wifiToken = oldWorker
        state.wifiToken = null // network loss before the worker publishes its prepared request
        val newWorker = UUID.randomUUID()
        state.wifiToken = newWorker
        assertFalse(state.publishWifi(oldWorker, Pending()) { fail("stale worker started watcher") })
        assertEquals(newWorker, state.wifiToken)
        assertNull(state.pending)
        val current = Pending()
        assertTrue(state.publishWifi(newWorker, current) {})
        assertFalse(state.publishWifi(oldWorker, Pending()) { fail("stale worker started watcher") })
        assertSame(current, state.pending)
    }

    @Test
    fun cancelledAuthorizationRejectsLateSuccessTimeoutAndDisconnectAgainstReplacement() {
        val state = UnwrapOperationState<Pending> { it.token }
        val old = Pending()
        state.pending = old
        assertSame(old, state.cancelMatching { it.wifi })
        val current = Pending()
        state.pending = current
        assertFalse(state.isActive(old.token))
        assertNull(state.beginResponse(old.token)) // delayed biometric success
        assertNull(state.takePending(old.token)) // delayed timeout or peer-disconnect callback
        assertTrue(state.isActive(current.token))
        assertSame(current, state.beginResponse(current.token))
        assertNull(state.beginResponse(current.token)) // response handoff is one-shot
        assertSame(current, state.takeResponse(current.token))
        assertNull(state.takeResponse(current.token))
    }

    @Test
    fun cancellationAfterResponseHandoffCannotCompleteOrClearReplacement() {
        val state = UnwrapOperationState<Pending> { it.token }
        val old = Pending()
        state.pending = old
        assertSame(old, state.beginResponse(old.token))
        assertSame(old, state.cancelMatching { it.wifi })
        val current = Pending()
        state.pending = current
        assertSame(current, state.beginResponse(current.token))
        assertNull(state.takeResponse(old.token))
        assertSame(current, state.response)
    }

    @Test
    fun wifiCancellationDoesNotCancelOtherTransportAndWorkerCannotOverwritePending() {
        val state = UnwrapOperationState<Pending> { it.token }
        val usb = Pending(wifi = false)
        state.pending = usb
        assertNull(state.cancelMatching { it.wifi })
        val worker = UUID.randomUUID()
        state.wifiToken = worker
        assertFalse(state.publishWifi(worker, Pending()) { fail("busy operation started watcher") })
        assertSame(usb, state.pending)
    }

    @Test
    fun qrDisplayCannotRestartTheLifetimeOrOutliveTheSignedDeadline() {
        val deadline = QrResponseDeadline(11_000, 10_123, 100)
        assertEquals(877L, deadline.remaining(10_123, 100))
        assertEquals(1L, deadline.remaining(10_999, 976))
        assertEquals(0L, deadline.remaining(11_000, 110))
        assertEquals(0L, deadline.remaining(9_000, 977))
        assertEquals(0L, QrResponseDeadline(11_000, 11_001, 100).remaining(11_001, 100))
    }

    @Test
    fun promptAndSendTimeoutUseEarlierOfLocalLimitAndInclusiveRequestExpiry() {
        assertEquals(60_000L, unwrapTimeoutMillis(310, 10_123, 60_000))
        assertEquals(30_000L, unwrapTimeoutMillis(310, 10_123, PhoneStreamSession.WRITE_TIMEOUT_MS))
        assertEquals(877L, unwrapTimeoutMillis(10, 10_123, 60_000))
        assertEquals(1L, unwrapTimeoutMillis(10, 10_999, PhoneStreamSession.WRITE_TIMEOUT_MS))
        assertEquals(0L, unwrapTimeoutMillis(10, 11_000, 60_000))
        assertEquals(0L, unwrapTimeoutMillis(10, -1, 60_000))
    }

    @Test
    fun currentTokenDoesNotExtendVerificationWhileTheTimeoutIsQueued() {
        val state = UnwrapOperationState<Pending> { it.token }
        val owner = Pending()
        state.pending = owner
        val deadline = UnwrapDeadline(300, 1_000, 500, 60_000, "authentication_timeout")
        assertNull(deadline.elapsedReason(60_999, 60_499))
        assertTrue(state.isActive(owner.token))
        assertEquals("authentication_timeout", deadline.elapsedReason(61_000, 60_500))
        assertEquals("authentication_timeout", deadline.elapsedReason(1_000, 60_501))
        assertEquals("request_expired", deadline.elapsedReason(301_000, 600))
        assertEquals(61_000L, deadline.deadlineUnixMs)
    }

    @Test
    fun firstDeadlineWinsEvenIfBothHaveElapsedOrTheWallClockMovesBack() {
        for ((limit, reason) in listOf(60_000L to "authentication_timeout", 30_000L to "send_timeout")) {
            val localFirst = UnwrapDeadline(100, 101_000 - limit - 1, 10, limit, reason)
            assertEquals(reason, localFirst.timeoutReason)
            assertEquals(reason, localFirst.failureReason(reason, 102_000, limit + 1_010))
            for (delta in listOf(0L, 1L)) {
                val signedFirst = UnwrapDeadline(100, 101_000 - limit + delta, 10, limit, reason)
                assertEquals("request_expired", signedFirst.timeoutReason)
                assertEquals("request_expired", signedFirst.elapsedReason(50_000, 10 + limit - delta))
                assertNull(signedFirst.elapsedReason(100_999, 9 + limit - delta))
            }
        }
    }
}
