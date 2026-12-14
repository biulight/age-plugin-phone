package io.github.biulight.phone_identity

import java.nio.file.Files
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class WifiAutoListenTest {
    @After
    fun resetCoordinator() {
        WifiAutoListenForegroundCoordinator.resetForTest()
    }

    @Test
    fun settingDefaultsOffPersistsAndFailsClosedOnCorruption() {
        val directory = Files.createTempDirectory("wifi-auto-listen-test").toFile()
        try {
            val setting = WifiAutoListenSetting(directory)
            assertFalse(setting.enabled())
            setting.setEnabled(true)
            assertTrue(WifiAutoListenSetting(directory).enabled())
            directory.resolve("wifi-auto-listen-v1").writeBytes(byteArrayOf(1, 2, 3))
            assertFalse(WifiAutoListenSetting(directory).enabled())
            setting.setEnabled(false)
            assertFalse(setting.enabled())
        } finally {
            directory.deleteRecursively()
        }
    }

    @Test
    fun foregroundStateIsDeliveredAcrossRegistration() {
        val states = mutableListOf<Boolean>()
        val owner = Any()
        WifiAutoListenForegroundCoordinator.onStart()
        WifiAutoListenForegroundCoordinator.register(owner, states::add)
        WifiAutoListenForegroundCoordinator.onStop()
        WifiAutoListenForegroundCoordinator.unregister(owner)
        WifiAutoListenForegroundCoordinator.onStart()
        assertEquals(listOf(true, false), states)
    }

    @Test
    fun bindRetryBackoffIsBounded() {
        val retry = WifiAutoListenRetryPolicy()
        val scheduled = mutableListOf<Long>()
        fun failAfter(ms: Long) {
            retry.scheduleAfterFailure(7, 7, true, ms) { scheduled.add(it) }
        }
        repeat(7) { failAfter(0) }
        assertEquals(listOf(1_000L, 2_000L, 4_000L, 8_000L, 16_000L, 30_000L, 30_000L), scheduled)
        scheduled.clear()
        retry.scheduleAfterFailure(null, 7, true, 60_000) { error("cancelled worker rearmed") }
        retry.scheduleAfterFailure(6, 7, true, 60_000) { error("stale worker rearmed") }
        failAfter(29_999)
        failAfter(30_000)
        failAfter(100)
        retry.reset()
        retry.scheduleAfterFailure(7, 7, false, 0) { scheduled.add(it) }
        failAfter(0)
        assertEquals(listOf(30_000L, 1_000L, 2_000L, 1_000L, 1_000L), scheduled)
    }
}
