package io.github.biulight.phone_identity

import java.util.UUID
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class RuntimeFeedbackTest {
    @Test
    fun nativeAndScheduledTimeoutsRespectSignedExpiryWithoutOverwritingOtherFailures() {
        val feedback = RuntimeFeedback {}
        for (transport in RequestTransport.values()) {
            val timeouts = mutableMapOf("authentication_timeout" to "timed_out")
            if (transport != RequestTransport.QR) timeouts["send_timeout"] = "send_timed_out"
            for ((reason, outcome) in timeouts) {
                val deadline = UnwrapDeadline(SignedRequestDeadline(100, 100_000, 0), 100_000, 0, 30_000, reason)
                feedback.finish(transport, deadline.failureReason(reason, 100_999, 999), 100)
                assertEquals(RuntimeFeedback.Result(transport.wireName, outcome, 100), feedback.lastRequest)
                feedback.finish(transport, deadline.failureReason(reason, 101_000, 1_000), 101)
                assertEquals(RuntimeFeedback.Result(transport.wireName, "request_expired", 101), feedback.lastRequest)
            }
        }
        for (reason in listOf("user_cancelled", "wifi_transport_failed", "usb_transport_failed", "left_foreground")) {
            val deadline = UnwrapDeadline(SignedRequestDeadline(100, 100_000, 0), 100_000, 0, 60_000, "authentication_timeout")
            assertEquals(reason, deadline.failureReason(reason, 101_000, 1_000))
        }
    }

    @Test
    fun displayHintsCannotInsertLinesOrOverrideTextDirection() {
        assertEquals("电脑 example", displayHint("电脑\nexample"))
        assertEquals("user  shown", displayHint("user\u202e\u2028shown\u0000"))
    }

    @Test
    fun reportsOnlyCoarseOutcomesAndClearsWithIdentity() {
        var changes = 0
        val feedback = RuntimeFeedback { changes++ }
        assertNull(feedback.lastRequest)
        val cases = listOf(
            null to "response_sent",
            "user_cancelled" to "cancelled",
            "authentication_timeout" to "timed_out",
            "request_expired" to "request_expired",
            "send_timeout" to "send_timed_out",
            "wifi_transport_failed" to "connection_lost",
            "left_foreground" to "interrupted",
            "authentication_failed" to "failed",
            "unrecognized_internal_error" to "failed",
        )
        cases.forEachIndexed { index, (error, outcome) ->
            feedback.finish(RequestTransport.WIFI, error, index.toLong())
            assertEquals(RuntimeFeedback.Result("wifi", outcome, index.toLong()), feedback.lastRequest)
        }
        feedback.clear()
        assertNull(feedback.lastRequest)
        assertEquals(cases.size + 1, changes)
    }

    @Test
    fun manualOutcomesReplaceThePreviousWifiResultWithoutClaimingDecryption() {
        val feedback = RuntimeFeedback {}
        feedback.finish(RequestTransport.WIFI, "user_cancelled", 1)
        feedback.finish(RequestTransport.USB, "usb_transport_failed", 2)
        assertEquals(RuntimeFeedback.Result("usb", "connection_lost", 2), feedback.lastRequest)
        feedback.finish(RequestTransport.USB, null, 3)
        assertEquals(RuntimeFeedback.Result("usb", "response_sent", 3), feedback.lastRequest)
        feedback.finish(RequestTransport.QR, "response_timeout", 4)
        assertEquals(RuntimeFeedback.Result("qr", "request_expired", 4), feedback.lastRequest)
        feedback.finish(RequestTransport.QR, null, 5)
        assertEquals(RuntimeFeedback.Result("qr", "response_displayed", 5), feedback.lastRequest)
        feedback.finish(RequestTransport.QR, "left_foreground", 6)
        assertEquals(RuntimeFeedback.Result("qr", "interrupted", 6), feedback.lastRequest)
    }

    @Test
    fun cancelledSendAndLateCallbacksLeaveTheNextRequestAlone() {
        val state = UnwrapOperationState<UUID> { it }
        var changes = 0
        val feedback = RuntimeFeedback { changes++ }
        val first = UUID.randomUUID()
        state.pending = first
        state.beginResponse(first)
        state.cancelMatching { it == first }?.let { feedback.finish(RequestTransport.WIFI, "wifi_transport_failed", 1) }
        val worker = UUID.randomUUID()
        val second = UUID.randomUUID()
        state.wifiToken = worker
        assertTrue(state.publishWifi(worker, second) {})
        state.takeResponse(first)?.let { feedback.finish(RequestTransport.WIFI, null, 2) }
        assertEquals("connection_lost", feedback.lastRequest?.outcome)
        assertTrue(state.isActive(second))
        state.beginResponse(second)
        state.takeResponse(second)?.let { feedback.finish(RequestTransport.WIFI, null, 3) }
        state.takePending(first)?.let { feedback.finish(RequestTransport.WIFI, "authentication_timeout", 4) }
        assertEquals(RuntimeFeedback.Result("wifi", "response_sent", 3), feedback.lastRequest)
        assertEquals(2, changes)
    }
}
