package io.github.biulight.phone_identity

import java.util.UUID
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class RuntimeFeedbackTest {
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
            "request_expired" to "timed_out",
            "send_timeout" to "timed_out",
            "wifi_transport_failed" to "connection_lost",
            "left_foreground" to "interrupted",
            "authentication_failed" to "failed",
            "unrecognized_internal_error" to "failed",
        )
        cases.forEachIndexed { index, (error, outcome) ->
            feedback.finishWifi(error, index.toLong())
            assertEquals(RuntimeFeedback.Result("wifi", outcome, index.toLong()), feedback.lastRequest)
        }
        feedback.clear()
        assertNull(feedback.lastRequest)
        assertEquals(cases.size + 1, changes)
    }

    @Test
    fun cancelledSendAndLateCallbacksLeaveTheNextRequestAlone() {
        val state = UnwrapOperationState<UUID> { it }
        var changes = 0
        val feedback = RuntimeFeedback { changes++ }
        val first = UUID.randomUUID()
        state.pending = first
        state.beginResponse(first)
        state.cancelMatching { it == first }?.let { feedback.finishWifi("wifi_transport_failed", 1) }
        val worker = UUID.randomUUID()
        val second = UUID.randomUUID()
        state.wifiToken = worker
        assertTrue(state.publishWifi(worker, second) {})
        state.takeResponse(first)?.let { feedback.finishWifi(null, 2) }
        assertEquals("connection_lost", feedback.lastRequest?.outcome)
        assertTrue(state.isActive(second))
        state.beginResponse(second)
        state.takeResponse(second)?.let { feedback.finishWifi(null, 3) }
        state.takePending(first)?.let { feedback.finishWifi("authentication_timeout", 4) }
        assertEquals(RuntimeFeedback.Result("wifi", "response_sent", 3), feedback.lastRequest)
        assertEquals(2, changes)
    }
}
