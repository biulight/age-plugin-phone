package io.github.biulight.phone_identity

import java.io.ByteArrayInputStream
import java.io.ByteArrayOutputStream
import java.io.IOException
import java.io.OutputStream
import java.io.PipedInputStream
import java.io.PipedOutputStream
import java.net.InetSocketAddress
import java.net.Socket
import java.util.UUID
import java.util.concurrent.CompletableFuture
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicInteger
import java.util.concurrent.atomic.AtomicReference
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Assert.assertThrows
import org.junit.Test

class StreamTransportTest {
    @Test
    fun roundTripsBoundedOpaqueMessage() {
        val encoded = ByteArrayOutputStream()
        val sessionId = ByteArray(16) { it.toByte() }
        StreamTransportCodec.write(
            encoded,
            PhoneStreamSession.Purpose.PAIRING,
            StreamTransportCodec.DESKTOP_REQUEST,
            sessionId,
            byteArrayOf(1, 2, 3),
        )
        val decoded = StreamTransportCodec.read(
            ByteArrayInputStream(encoded.toByteArray()),
            PhoneStreamSession.Purpose.PAIRING,
            StreamTransportCodec.DESKTOP_REQUEST,
            null,
        )
        assertArrayEquals(sessionId, decoded.sessionId)
        assertArrayEquals(byteArrayOf(1, 2, 3), decoded.body)
    }

    @Test
    fun rejectsWrongPurposeDirectionSessionAndVersion() {
        val sessionId = ByteArray(16) { 7 }
        val encoded = ByteArrayOutputStream().also {
            StreamTransportCodec.write(
                it,
                PhoneStreamSession.Purpose.PAIRING,
                StreamTransportCodec.DESKTOP_REQUEST,
                sessionId,
                byteArrayOf(1),
            )
        }.toByteArray()
        assertThrows(StreamTransportException::class.java) {
            StreamTransportCodec.read(
                ByteArrayInputStream(encoded),
                PhoneStreamSession.Purpose.UNWRAP,
                StreamTransportCodec.DESKTOP_REQUEST,
                null,
            )
        }
        assertThrows(StreamTransportException::class.java) {
            StreamTransportCodec.read(
                ByteArrayInputStream(encoded),
                PhoneStreamSession.Purpose.PAIRING,
                StreamTransportCodec.PHONE_RESPONSE,
                null,
            )
        }
        assertThrows(StreamTransportException::class.java) {
            StreamTransportCodec.read(
                ByteArrayInputStream(encoded),
                PhoneStreamSession.Purpose.PAIRING,
                StreamTransportCodec.DESKTOP_REQUEST,
                ByteArray(16),
            )
        }
        encoded[5] = 2
        assertThrows(StreamTransportException::class.java) {
            StreamTransportCodec.read(
                ByteArrayInputStream(encoded),
                PhoneStreamSession.Purpose.PAIRING,
                StreamTransportCodec.DESKTOP_REQUEST,
                null,
            )
        }
    }

    @Test
    fun rejectsOversizeAndTruncation() {
        val oversized = ByteArrayOutputStream().also {
            StreamTransportCodec.write(
                it,
                PhoneStreamSession.Purpose.UNWRAP,
                StreamTransportCodec.DESKTOP_REQUEST,
                ByteArray(16),
                byteArrayOf(),
            )
        }.toByteArray()
        oversized[24] = 1
        assertThrows(StreamTransportException::class.java) {
            StreamTransportCodec.read(
                ByteArrayInputStream(oversized),
                PhoneStreamSession.Purpose.UNWRAP,
                StreamTransportCodec.DESKTOP_REQUEST,
                null,
            )
        }
        assertThrows(StreamTransportException::class.java) {
            StreamTransportCodec.read(
                ByteArrayInputStream(ByteArray(27)),
                PhoneStreamSession.Purpose.UNWRAP,
                StreamTransportCodec.DESKTOP_REQUEST,
                null,
            )
        }
    }

    @Test
    fun peerDisconnectNotifiesExactlyOnce() {
        val input = PipedInputStream()
        val output = PipedOutputStream(input)
        val notified = CountDownLatch(1)
        val calls = AtomicInteger()
        PeerDisconnectMonitor(input) {
            calls.incrementAndGet()
            notified.countDown()
        }.start()

        output.close()

        assertTrue(notified.await(1, TimeUnit.SECONDS))
        assertEquals(1, calls.get())
    }

    @Test
    fun unexpectedDesktopByteIsTerminal() {
        val input = PipedInputStream()
        val output = PipedOutputStream(input)
        val notified = CountDownLatch(1)
        PeerDisconnectMonitor(input) { notified.countDown() }.start()

        output.write(1)
        output.flush()

        assertTrue(notified.await(1, TimeUnit.SECONDS))
        output.close()
    }

    @Test
    fun localSuppressionDoesNotReportPeerLoss() {
        val input = PipedInputStream()
        val output = PipedOutputStream(input)
        val notified = CountDownLatch(1)
        val monitor = PeerDisconnectMonitor(input) { notified.countDown() }
        monitor.start()

        monitor.suppress()
        output.close()

        assertFalse(notified.await(100, TimeUnit.MILLISECONDS))
    }

    @Test
    fun lateWriterCannotStartSendingEvenBeforeTheTimeoutCallbackClosesTheSession() {
        val output = ByteArrayOutputStream()
        val session = unwrapSession(output)
        val deadline = UnwrapDeadline(SignedRequestDeadline(300, 1_000, 500), 1_000, 500, 30_000, "send_timeout")
        val response = byteArrayOf(1, 2, 3)
        val completed = CompletableFuture<Boolean>()
        session.sendUnwrapResponse(response, canWrite = {
            deadline.elapsedReason(31_000, 30_500) == null
        }) { completed.complete(it) }
        assertFalse(completed.get(1, TimeUnit.SECONDS))
        assertEquals(0, output.size())
        assertArrayEquals(ByteArray(3), response)
    }

    @Test
    fun writerAfterClockRollbackCannotSendBeyondTheOriginalSignedWindow() {
        val output = ByteArrayOutputStream()
        val session = unwrapSession(output)
        val signed = SignedRequestDeadline(100, 100_000, 0)
        val auth = UnwrapDeadline(signed, 100_000, 0, 60_000, "authentication_timeout")
        assertNull(auth.elapsedReason(99_900, 900))
        val send = UnwrapDeadline(signed, 99_950, 950, PhoneStreamSession.WRITE_TIMEOUT_MS, "send_timeout")
        val response = byteArrayOf(1, 2, 3)
        val completed = CompletableFuture<Boolean>()
        session.sendUnwrapResponse(response, canWrite = {
            send.elapsedReason(100_100, 1_100) == null
        }) { completed.complete(it) }
        assertFalse(completed.get(1, TimeUnit.SECONDS))
        assertEquals(0, output.size())
        assertArrayEquals(ByteArray(3), response)
    }

    @Test
    fun sendTimeoutWinsOverQueuedSuccessAndNewRequestUsesItsOwnSession() {
        val operations = UnwrapOperationState<UUID> { it }
        val old = UUID.randomUUID()
        operations.pending = old
        assertEquals(old, operations.beginResponse(old))
        val queued = CompletableFuture<() -> UUID?>()
        val session = unwrapSession(ByteArrayOutputStream())
        session.sendUnwrapResponse(byteArrayOf(1)) { sent ->
            queued.complete {
                assertTrue(sent)
                operations.takeResponse(old)
            }
        }
        val lateSuccess = queued.get(1, TimeUnit.SECONDS)
        assertEquals(old, operations.takeResponse(old)) // timeout is processed first
        session.close()
        val retry = UUID.randomUUID()
        operations.pending = retry
        assertEquals(retry, operations.beginResponse(retry))
        assertEquals(null, lateSuccess())
        assertEquals(retry, operations.takeResponse(retry))
        assertEquals(null, operations.takeResponse(retry)) // late timeout after success
    }

    @Test
    fun blockedResponseReturnsToCallerAndCancellationCannotCompleteReplacement() {
        val entered = CountDownLatch(1)
        val releaseWriter = CountDownLatch(1)
        val finished = CountDownLatch(1)
        val sent = AtomicReference<Boolean>()
        val caller = Thread.currentThread()
        val writer = AtomicReference<Thread>()
        val output = object : OutputStream() {
            override fun write(value: Int) {
                writer.set(Thread.currentThread())
                entered.countDown()
                releaseWriter.await(3, TimeUnit.SECONDS)
                throw IOException()
            }
        }
        val session = unwrapSession(output)
        val response = byteArrayOf(7, 8, 9)
        val operations = UnwrapOperationState<UUID> { it }
        val old = UUID.randomUUID()
        val replacement = UUID.randomUUID()
        operations.pending = old
        assertEquals(old, operations.beginResponse(old))
        session.sendUnwrapResponse(response) {
            sent.set(it)
            finished.countDown()
        }
        try {
            assertTrue(entered.await(1, TimeUnit.SECONDS))
            assertTrue(writer.get() !== caller)
            assertEquals(1L, finished.count)
            assertEquals(old, operations.cancelMatching { it == old })
            session.close()
            operations.pending = replacement
            assertEquals(replacement, operations.beginResponse(replacement))
        } finally {
            releaseWriter.countDown()
        }
        assertTrue(finished.await(1, TimeUnit.SECONDS))
        assertFalse(sent.get())
        assertArrayEquals(ByteArray(3), response)
        assertEquals(null, operations.takeResponse(old))
        assertEquals(replacement, operations.takeResponse(replacement))
    }

    @Test
    fun wifiRejectionClosesWithoutWritingForEveryFailure() {
        val body = byteArrayOf(1)
        for (category in PairingStateStore.Category.values()) {
            val output = ByteArrayOutputStream()
            val session = unwrapSession(output)
            val error = PairingStateStore.PairingStateException(category)
            val notice = session.closeFailedWifiUnwrap(error, body, 100L)
            assertEquals(category == PairingStateStore.Category.REPLAY, notice != null)
            assertEquals(null, session.closeFailedWifiUnwrap(error, body, 101L))
            assertThrows(IllegalStateException::class.java) { session.receiveRequest() }
            assertEquals(0, output.size())
        }
    }

    @Test
    fun observedPeerLossPreventsWriteEvenWhenCallbackIsStillQueued() {
        val output = ByteArrayOutputStream()
        val session = unwrapSession(output)
        val disconnected = CountDownLatch(1)
        session.watchPeerDisconnect { disconnected.countDown() }
        assertTrue(disconnected.await(1, TimeUnit.SECONDS))
        val response = byteArrayOf(1, 2)
        val sent = CompletableFuture<Boolean>()
        session.sendUnwrapResponse(response) { sent.complete(it) }
        assertFalse(sent.get(1, TimeUnit.SECONDS))
        assertEquals(0, output.size())
        assertArrayEquals(ByteArray(2), response)
    }

    private fun unwrapSession(output: OutputStream): PhoneStreamSession {
        val request = ByteArrayOutputStream()
        StreamTransportCodec.write(
            request,
            PhoneStreamSession.Purpose.UNWRAP,
            StreamTransportCodec.DESKTOP_REQUEST,
            ByteArray(16),
            byteArrayOf(1),
        )
        val input = ByteArrayInputStream(request.toByteArray())
        val socket = object : Socket() {
            override fun getInputStream() = input
            override fun getOutputStream() = output
        }
        return PhoneStreamSession.fromAccepted(socket, PhoneStreamSession.Purpose.UNWRAP).also {
            it.receiveRequest()
        }
    }

    @Test
    fun foregroundWifiListenerAcceptsOneBoundedUnwrap() {
        val listener = PhoneWifiListener.start(0)
        val port = listener.localPort
        val response = AtomicReference<ByteArray>()
        val client = Thread {
            Socket().use { socket ->
                socket.soTimeout = 1_000
                socket.connect(InetSocketAddress("127.0.0.1", listener.localPort), 1_000)
                val sessionId = ByteArray(16) { 9 }
                StreamTransportCodec.write(
                    socket.getOutputStream(),
                    PhoneStreamSession.Purpose.UNWRAP,
                    StreamTransportCodec.DESKTOP_REQUEST,
                    sessionId,
                    byteArrayOf(4, 5, 6),
                )
                socket.getOutputStream().flush()
                response.set(
                    StreamTransportCodec.read(
                        socket.getInputStream(),
                        PhoneStreamSession.Purpose.UNWRAP,
                        StreamTransportCodec.PHONE_RESPONSE,
                        sessionId,
                    ).body,
                )
            }
        }.apply { start() }

        val session = listener.acceptUnwrap()
        assertArrayEquals(byteArrayOf(4, 5, 6), session.receiveRequest())
        val sent = CompletableFuture<Boolean>()
        val encrypted = byteArrayOf(7, 8, 9)
        session.watchPeerDisconnect { sent.complete(false) }
        session.sendUnwrapResponse(encrypted) { sent.complete(it) }
        assertTrue(sent.get(1, TimeUnit.SECONDS))
        assertArrayEquals(ByteArray(3), encrypted)
        client.join(1_000)

        assertFalse(client.isAlive)
        assertArrayEquals(byteArrayOf(7, 8, 9), response.get())
        PhoneWifiListener.start(port).close()
    }

    @Test
    fun closingForegroundWifiListenerCancelsBlockedAcceptAndReleasesPort() {
        val listener = PhoneWifiListener.start(port = 0, acceptTimeoutMs = 0)
        val port = listener.localPort
        val entered = CountDownLatch(1)
        val completed = CountDownLatch(1)
        val rejected = AtomicReference(false)
        Thread {
            entered.countDown()
            try {
                listener.acceptUnwrap()
            } catch (_: StreamTransportException) {
                rejected.set(true)
            } finally {
                completed.countDown()
            }
        }.start()

        assertTrue(entered.await(1, TimeUnit.SECONDS))
        listener.close()
        assertTrue(completed.await(1, TimeUnit.SECONDS))
        assertTrue(rejected.get())

        PhoneWifiListener.start(port).close()
    }

    @Test
    fun foregroundWifiListenerReportsAcceptTimeoutAndReleasesPort() {
        val listener = PhoneWifiListener.start(port = 0, acceptTimeoutMs = 25)
        val port = listener.localPort

        assertThrows(WifiListenerTimeoutException::class.java) { listener.acceptUnwrap() }
        PhoneWifiListener.start(port).close()
    }

    @Test
    fun closingAcceptedWifiSessionDisconnectsPeer() {
        val listener = PhoneWifiListener.start(0)
        val peerClosed = AtomicReference(false)
        val client = Thread {
            Socket().use { socket ->
                socket.soTimeout = 1_000
                socket.connect(InetSocketAddress("127.0.0.1", listener.localPort), 1_000)
                peerClosed.set(
                    try {
                        socket.getInputStream().read() == -1
                    } catch (_: Exception) {
                        true
                    },
                )
            }
        }.apply { start() }

        val session = listener.acceptUnwrap()
        session.close()
        listener.close()
        client.join(1_000)

        assertFalse(client.isAlive)
        assertTrue(peerClosed.get())
    }
}
