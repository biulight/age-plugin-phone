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
    fun preparationAndQueueDelayCountAgainstTheValidatedWindow() {
        val signed = SignedRequestDeadline(300, 0, 50)
        assertEquals(301_000L, signed.remaining(0, 50))
        val queued = UnwrapDeadline(signed, 1_000, 301_050, 60_000, "authentication_timeout")
        assertEquals(0L, queued.timeoutMillis)
        assertEquals("request_expired", queued.timeoutReason)
        assertEquals(0L, signed.remaining(1_000, 301_051))
        assertEquals(0L, SignedRequestDeadline(1, 2_000, 0).remaining(500, 1))
    }

    @Test
    fun signedTimeCannotRestartAtPromptDeliveryOrQrHandoff() {
        val signed = SignedRequestDeadline(100, 100_000, 0)
        val auth = UnwrapDeadline(signed, 100_100, 100, 60_000, "authentication_timeout")
        assertNull(auth.elapsedReason(99_900, 900))
        val send = UnwrapDeadline(signed, 99_950, 950, 30_000, "send_timeout")
        assertEquals(50L, send.timeoutMillis)
        assertEquals(100_000L, send.deadlineUnixMs)
        assertEquals("request_expired", send.timeoutReason)
        assertNull(send.elapsedReason(99_999, 999))
        assertEquals("request_expired", send.elapsedReason(100_100, 1_100))
        assertEquals(0L, signed.remaining(100_100, 1_100))
        assertEquals(0L, UnwrapDeadline(signed, 90_000, 1_101, 30_000, "send_timeout").timeoutMillis)

        val qr = SignedRequestDeadline(100, 100_000, 0)
        assertEquals(50L, qr.remaining(99_950, 950))
        assertEquals(0L, qr.remaining(100_100, 1_100))
    }

    @Test
    fun aShorterObservedLifetimeSticksButLocalVerificationLimitDoesNotCarryOver() {
        val signed = SignedRequestDeadline(300, 1_000, 0)
        val auth = UnwrapDeadline(signed, 1_000, 0, 60_000, "authentication_timeout")
        assertNull(auth.elapsedReason(60_500, 59_500))
        val send = UnwrapDeadline(signed, 60_600, 59_600, 30_000, "send_timeout")
        assertEquals(30_000L, send.timeoutMillis)
        assertEquals("send_timeout", send.timeoutReason)
        assertNull(send.elapsedReason(61_000, 60_000))
        assertEquals(100L, signed.remaining(300_900, 60_001))
        assertEquals(99L, signed.remaining(61_002, 60_002))
        assertEquals("request_expired", send.elapsedReason(61_101, 60_101))
    }

    @Test
    fun qrDisplayCannotRestartTheLifetimeOrOutliveTheSignedDeadline() {
        val deadline = SignedRequestDeadline(10, 10_123, 100)
        assertEquals(877L, deadline.remaining(10_123, 100))
        assertEquals(1L, deadline.remaining(10_999, 976))
        assertEquals(0L, SignedRequestDeadline(10, 10_123, 100).remaining(11_000, 110))
        assertEquals(0L, deadline.remaining(9_000, 977))
        assertEquals(0L, SignedRequestDeadline(10, 11_001, 100).remaining(11_001, 100))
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
        val signed = SignedRequestDeadline(300, 1_000, 500)
        val deadline = UnwrapDeadline(signed, 1_000, 500, 60_000, "authentication_timeout")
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
            fun stage(start: Long) = UnwrapDeadline(SignedRequestDeadline(100, start, 10), start, 10, limit, reason)
            val localFirst = stage(101_000 - limit - 1)
            assertEquals(reason, localFirst.timeoutReason)
            assertEquals(reason, localFirst.failureReason(reason, 102_000, limit + 1_010))
            for (delta in listOf(0L, 1L)) {
                val signedFirst = stage(101_000 - limit + delta)
                assertEquals("request_expired", signedFirst.timeoutReason)
                assertEquals("request_expired", signedFirst.elapsedReason(50_000, 10 + limit - delta))
                assertNull(signedFirst.elapsedReason(100_999, 9 + limit - delta))
            }
        }
    }
}
