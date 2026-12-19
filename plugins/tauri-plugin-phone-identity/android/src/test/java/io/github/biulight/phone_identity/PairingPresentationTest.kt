package io.github.biulight.phone_identity

import org.junit.Assert.*
import org.junit.Test

class PairingPresentationTest {
    private val original = "0123456789abcdef".repeat(4)
    private val model = PairingPresentation(original, 1234L)

    @Test fun onlyExactDisplayRoundTrips() {
        assertEquals(List(4) { "0123 4567 89ab cdef" }, model.grouped.lines())
        assertEquals(original, model.readDisplayed(model.grouped))
        for (i in model.grouped.indices) {
            val changed = model.grouped.replaceRange(i, i + 1, if (model.grouped[i] == '0') "1" else "0")
            assertNull(model.readDisplayed(changed))
        }
        assertNull(model.readDisplayed(model.grouped.replace(" ", "  ")))
        assertNull(model.readDisplayed(model.grouped + "\n"))
        assertNull(model.readDisplayed(model.grouped.uppercase()))
        for (bad in listOf(original.dropLast(1), original.uppercase(), "0".repeat(63) + "g")) {
            assertTrue(runCatching { PairingPresentation(bad, 0L) }.isFailure)
        }
    }

    @Test fun expiryDoesNotDependOnTimerDelivery() {
        assertEquals(300L, model.remainingSeconds(1234L))
        assertEquals(1L, model.remainingSeconds(301233L))
        assertEquals(0L, model.remainingSeconds(301234L))
        assertEquals(0L, model.remainingSeconds(401234L))
        assertEquals(0L, model.remainingSeconds(1233L))
    }
}
