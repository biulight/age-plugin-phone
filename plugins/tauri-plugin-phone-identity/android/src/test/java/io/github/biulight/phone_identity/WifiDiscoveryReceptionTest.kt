package io.github.biulight.phone_identity

import java.net.DatagramPacket
import java.net.DatagramSocket
import java.net.InetSocketAddress
import java.net.SocketException
import java.util.concurrent.CountDownLatch
import java.util.concurrent.FutureTask
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicInteger
import org.junit.Assert.assertEquals
import org.junit.Assert.assertThrows
import org.junit.Test

class WifiDiscoveryReceptionTest {
    @Test
    fun persistentReceiveFailureDoesNotLeaveAReadySpinningResponder() {
        val reads = AtomicInteger()
        val failed = CountDownLatch(1)
        val releases = AtomicInteger()
        val socket = object : DatagramSocket(null as java.net.SocketAddress?) {
            override fun receive(packet: DatagramPacket) {
                // Bound the test even if the worker ignores every exception.
                if (reads.incrementAndGet() > 3) {
                    failed.countDown()
                    return super.receive(packet)
                }
                throw SocketException("synthetic receive failure")
            }
        }
        PhoneWifiListener.start(0, acceptTimeoutMs = 0).use { listener ->
            WifiDiscoveryResponder.start(
                PhoneStreamSession.Purpose.UNWRAP,
                { AutoCloseable { releases.incrementAndGet() } },
                createSocket = { socket },
                onFailure = { listener.close(); failed.countDown() },
            ) { null }.use { discovery ->
                assertEquals(true, failed.await(2, TimeUnit.SECONDS))
                assertEquals(false, discovery.running)
                assertEquals(false, listener.listening)
                assertEquals(true, socket.isClosed)
                assertEquals(3, reads.get())
            }
        }
        assertEquals(1, releases.get())
        PhoneWifiListener.start(0).use { replacement ->
            WifiDiscoveryResponder.start(PhoneStreamSession.Purpose.UNWRAP, { AutoCloseable {} }) { null }.use {
                assertEquals(true, wifiEndpointsReady(replacement, it))
            }
        }
    }

    @Test
    fun transientFailuresAndMalformedPacketsDoNotRetireAWorkingResponder() {
        val purpose = PhoneStreamSession.Purpose.UNWRAP
        val query = byteArrayOf(0x41, 0x50, 0x57, 0x44, 0, 1, 1, purpose.code.toByte()) + ByteArray(64)
        val deliveries = CountDownLatch(2)
        val failures = AtomicInteger()
        val socket = object : DatagramSocket(null as java.net.SocketAddress?) {
            var reads = 0
            override fun receive(packet: DatagramPacket) {
                when (++reads) {
                    1, 2, 4, 5, 7, 8 -> throw SocketException("transient")
                    3 -> packet.data = ByteArray(query.size)
                    6, 9 -> {
                        packet.data = query.copyOf()
                        packet.socketAddress = InetSocketAddress("127.0.0.1", 47142)
                    }
                    else -> super.receive(packet)
                }
            }

            override fun send(packet: DatagramPacket) { deliveries.countDown() }
        }
        WifiDiscoveryResponder.start(
            purpose, { AutoCloseable {} }, createSocket = { socket },
            onFailure = { failures.incrementAndGet() },
        ) { WifiDiscoveryCodec.responsePrefix(it) }.use { discovery ->
            assertEquals(true, deliveries.await(2, TimeUnit.SECONDS))
            assertEquals(true, discovery.running)
        }
        assertEquals(0, failures.get())
    }

    @Test
    fun retiredDiscoveryFailureCannotCloseTheReplacementOnTheSamePort() {
        val purpose = PhoneStreamSession.Purpose.UNWRAP
        val old = PhoneWifiListener.start(0)
        val port = old.localPort
        val failed = CountDownLatch(1)
        val release = CountDownLatch(1)
        val finished = CountDownLatch(1)
        val socket = object : DatagramSocket(null as java.net.SocketAddress?) {
            override fun receive(packet: DatagramPacket) = throw SocketException("persistent")
        }
        old.use {
            WifiDiscoveryResponder.start(
                purpose, { AutoCloseable {} }, createSocket = { socket }, onFailure = {
                    failed.countDown()
                    release.await(3, TimeUnit.SECONDS)
                    old.close()
                    finished.countDown()
                },
            ) { null }.use { retired ->
                try {
                    assertEquals(true, failed.await(2, TimeUnit.SECONDS))
                    assertEquals(false, wifiEndpointsReady(old, retired))
                    old.close()
                    PhoneWifiListener.start(port).use { replacement ->
                        WifiDiscoveryResponder.start(purpose, { AutoCloseable {} }) { null }.use { discovery ->
                            release.countDown()
                            assertEquals(true, finished.await(2, TimeUnit.SECONDS))
                            assertEquals(true, wifiEndpointsReady(replacement, discovery))
                        }
                    }
                } finally {
                    release.countDown()
                }
            }
        }
    }

    @Test
    fun successfulDeliveryResetsOnlyTheSendFailureStreak() {
        val purpose = PhoneStreamSession.Purpose.UNWRAP
        val query = byteArrayOf(0x41, 0x50, 0x57, 0x44, 0, 1, 1, purpose.code.toByte()) + ByteArray(64)
        val stopped = CountDownLatch(1)
        val writes = AtomicInteger()
        val released = AtomicInteger()
        val socket = object : DatagramSocket(null as java.net.SocketAddress?) {
            override fun receive(packet: DatagramPacket) {
                if (writes.get() >= 6) return super.receive(packet)
                packet.data = query.copyOf()
                packet.socketAddress = InetSocketAddress("127.0.0.1", 47142)
            }

            override fun send(packet: DatagramPacket) {
                if (writes.incrementAndGet() != 3) throw SocketException("synthetic send failure")
            }
        }
        PhoneWifiListener.start(0, acceptTimeoutMs = 0).use { listener ->
            WifiDiscoveryResponder.start(
                purpose, { AutoCloseable { released.incrementAndGet() } },
                createSocket = { socket }, onFailure = { listener.close(); stopped.countDown() },
            ) { WifiDiscoveryCodec.responsePrefix(it) }.use { discovery ->
                assertEquals(true, stopped.await(2, TimeUnit.SECONDS))
                assertEquals(6, writes.get())
                assertEquals(false, wifiEndpointsReady(listener, discovery))
            }
        }
        assertEquals(1, released.get())
    }

    @Test
    fun repeatedSendFailuresWakeBlockedAcceptAndAllowSamePortRetry() {
        val purpose = PhoneStreamSession.Purpose.UNWRAP
        val sends = AtomicInteger()
        val accepting = CountDownLatch(1)
        val socket = object : DatagramSocket(null as java.net.SocketAddress?) {
            override fun receive(packet: DatagramPacket) {
                check(accepting.await(2, TimeUnit.SECONDS))
                if (sends.get() >= 3) return super.receive(packet)
                packet.data = byteArrayOf(0x41, 0x50, 0x57, 0x44, 0, 1, 1, purpose.code.toByte()) + ByteArray(64)
                packet.socketAddress = InetSocketAddress("127.0.0.1", 47142)
            }

            override fun send(packet: DatagramPacket) {
                sends.incrementAndGet()
                throw SocketException("synthetic send failure")
            }
        }
        val listener = PhoneWifiListener.start(0, acceptTimeoutMs = 0)
        val port = listener.localPort
        val retry = WifiAutoListenRetryPolicy()
        val queued = mutableListOf<() -> Unit>()
        listener.use {
            WifiDiscoveryResponder.start(
                purpose, { AutoCloseable {} }, createSocket = { socket }, onFailure = listener::close,
            ) { WifiDiscoveryCodec.responsePrefix(it) }.use {
                val waiting = FutureTask {
                    accepting.countDown()
                    try {
                        listener.acceptUnwrap().close()
                        error("unexpected session")
                    } catch (_: StreamTransportException) {
                        retry.scheduleAfterFailure(1, 1, true, 0) { delay ->
                            assertEquals(1_000L, delay)
                            queued.add {
                                PhoneWifiListener.start(port).use { replacement ->
                                    WifiDiscoveryResponder.start(purpose, { AutoCloseable {} }) { null }.use {
                                        assertEquals(true, wifiEndpointsReady(replacement, it))
                                    }
                                }
                            }
                        }
                    }
                }
                Thread(waiting).start()
                waiting.get(3, TimeUnit.SECONDS)
                assertEquals(3, sends.get())
            }
        }
        queued.single().invoke()
    }

    @Test
    fun closeReleasesOnceIncludingConcurrentLifecycleClosure() {
        val acquired = AtomicInteger()
        val released = AtomicInteger()
        val reception = WifiDiscoveryReception.acquire({ acquired.incrementAndGet() }, { released.incrementAndGet() })
        val threads = List(4) { Thread { reception.close() }.apply { start() } }
        threads.forEach { it.join() }
        reception.close()
        assertEquals(1, acquired.get())
        assertEquals(1, released.get())
    }

    @Test
    fun acquisitionFailureReleasesPartialOwnershipAndDoesNotCreateListener() {
        var released = 0
        assertThrows(IllegalStateException::class.java) {
            WifiDiscoveryReception.acquire({ throw IllegalStateException() }, { released += 1 })
        }
        assertEquals(1, released)
    }

    @Test
    fun readinessRequiresBothLiveEndpointsAndEndsOnAcceptOrClose() {
        PhoneWifiListener.start(0).use { listener ->
            assertEquals(false, wifiEndpointsReady(listener, null))
            val reception = WifiDiscoveryReception.acquire({}, {})
            WifiDiscoveryResponder.start(PhoneStreamSession.Purpose.UNWRAP, { reception }) { null }.use { discovery ->
                assertEquals(false, wifiEndpointsReady(null, discovery))
                assertEquals(true, wifiEndpointsReady(listener, discovery))
                java.net.Socket("127.0.0.1", listener.localPort).use {
                    listener.acceptUnwrap().close()
                    assertEquals(false, wifiEndpointsReady(listener, discovery))
                }
                discovery.close()
                PhoneWifiListener.start(0).use { replacement ->
                    assertEquals(false, wifiEndpointsReady(replacement, discovery))
                }
            }
        }
    }

    @Test
    fun listenerCloseAndBindFailureReleaseReception() {
        var released = 0
        val reception = WifiDiscoveryReception.acquire({}, { released += 1 })
        val responder = WifiDiscoveryResponder.start(PhoneStreamSession.Purpose.UNWRAP, { reception }) { null }
        responder.close()
        responder.close()
        assertEquals(1, released)
        DatagramSocket(null).use { occupied ->
            occupied.reuseAddress = false
            occupied.bind(InetSocketAddress("0.0.0.0", WifiDiscoveryCodec.DISCOVERY_PORT))
            val failed = WifiDiscoveryReception.acquire({}, { released += 1 })
            assertThrows(StreamTransportException::class.java) {
                WifiDiscoveryResponder.start(PhoneStreamSession.Purpose.UNWRAP, { failed }) { null }
            }
        }
        assertEquals(2, released)
    }
}
