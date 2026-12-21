package io.github.biulight.phone_identity

import com.fasterxml.jackson.databind.ObjectMapper
import com.fasterxml.jackson.databind.node.ArrayNode
import com.fasterxml.jackson.dataformat.cbor.CBORFactory
import java.io.File
import java.nio.channels.FileChannel
import java.nio.file.FileSystems
import java.nio.file.Files
import java.nio.file.Path
import java.nio.file.StandardCopyOption
import java.nio.file.StandardOpenOption
import java.nio.file.attribute.PosixFilePermission
import java.util.Base64
import java.util.UUID
import java.util.concurrent.ConcurrentHashMap
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertThrows
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

class PairingStateStoreTest {
    @get:Rule
    val temporary = TemporaryFolder()

    private val pairingVector = ObjectMapper().readTree(
        requireNotNull(javaClass.classLoader?.getResourceAsStream("pairing-transcript-v2.json")),
    )
    private val requestVector = ObjectMapper().readTree(
        requireNotNull(javaClass.classLoader?.getResourceAsStream("offline-envelope-v2.json")),
    )
    private val cbor = ObjectMapper(CBORFactory())

    @Test
    fun persistsPairingAndRejectsReplayAfterRestart() {
        val root = temporary.newFolder("restart")
        val record = record()
        val store = PairingStateStore.createAt(root, record, now(), 2, JvmDurableFileOperations)
        assertCategory(PairingStateStore.Category.LOCKED) {
            PairingStateStore.openAt(root, record.desktopId, record.identityId, JvmDurableFileOperations)
        }
        OfflineEnvelopeCrypto.verifyRequestAndConsume(request(), store, now())
        store.close()
        val stateFile = stateFiles(root).single()
        val consumed = stateFile.readBytes()

        val reopened = PairingStateStore.openAt(
            root,
            record.desktopId,
            record.identityId,
            JvmDurableFileOperations,
        )
        assertArrayEquals(record.offerDigest, reopened.pairingRecord().offerDigest)
        // A verification timeout leaves the signed request valid. Repeated deliveries must
        // hit the durable replay check, including the final valid Unix second.
        for (at in listOf(now(), now() + 60, expires())) {
            assertCategory(PairingStateStore.Category.REPLAY) {
                OfflineEnvelopeCrypto.verifyRequestAndConsume(request(), reopened, at)
            }
            assertArrayEquals(consumed, stateFile.readBytes())
        }
        assertThrows(OfflineEnvelopeCrypto.ProtocolException::class.java) {
            OfflineEnvelopeCrypto.verifyRequestAndConsume(request(), reopened, expires() + 1)
        }
        assertArrayEquals(consumed, stateFile.readBytes())
        reopened.deleteState()
        reopened.close()
        assertCategory(PairingStateStore.Category.MISSING) {
            PairingStateStore.openAt(root, record.desktopId, record.identityId, JvmDurableFileOperations)
        }
    }

    @Test
    fun localReplayNoticeBindsTheSignedBytesAndDeliveryAndExpires() {
        val root = temporary.newFolder()
        val record = record()
        val message = request()
        val frameId = ByteArray(16) { it.toByte() }
        PairingStateStore.createAt(root, record, now(), 2, JvmDurableFileOperations).use {
            OfflineEnvelopeCrypto.verifyRequestAndConsume(message, it, now())
        }
        PairingStateStore.openAt(root, record.desktopId, record.identityId, JvmDurableFileOperations).use { store ->
            val replay = assertThrows(PairingStateStore.PairingStateException::class.java) {
                OfflineEnvelopeCrypto.verifyRequestAndConsume(message, store, now() + 60)
            }
            val notice = requireNotNull(WifiReplayNotice.fromFailure(replay, frameId, message, 100L))
            assertEquals("0691309e29", notice.code)
            assertEquals(1L, notice.remainingMillis(20_099L))
            assertEquals(0L, notice.remainingMillis(20_100L))
            org.junit.Assert.assertNotEquals(
                notice.code, WifiReplayNotice.fromFailure(replay, ByteArray(16), message, 100L)?.code,
            )
            org.junit.Assert.assertNotEquals(
                notice.code, WifiReplayNotice.fromFailure(replay, frameId, message + 1, 100L)?.code,
            )
            for (error in listOf(OfflineEnvelopeCrypto.ProtocolException(), StreamTransportException()) +
                PairingStateStore.Category.values().filter { it != PairingStateStore.Category.REPLAY }
                    .map { PairingStateStore.PairingStateException(it) }
            ) {
                assertEquals(null, WifiReplayNotice.fromFailure(error, frameId, message, 100L))
            }
        }
    }

    @Test
    fun retryAfterReopenRequiresBothFreshRequestIdAndFreshNonce() {
        val root = temporary.newFolder("retry")
        val record = record()
        val verified = PairingStateStore.createAt(root, record, now(), 2, JvmDurableFileOperations).use {
            OfflineEnvelopeCrypto.verifyRequestAndConsume(request(), it, now())
        }
        // Test the durable store boundary, keeping the signed fixture unchanged.
        val original = verified.request
        val newId = original.requestId.copyOf().also { it[0] = (it[0].toInt() xor 1).toByte() }
        val newNonce = original.nonce.copyOf().also { it[0] = (it[0].toInt() xor 1).toByte() }
        val file = stateFiles(root).single()
        val before = file.readBytes()
        fun reopen() = PairingStateStore.openAt(root, record.desktopId, record.identityId, JvmDurableFileOperations)
        for (collision in listOf(original.copy(requestId = newId), original.copy(nonce = newNonce))) {
            reopen().use { store ->
                assertCategory(PairingStateStore.Category.REPLAY) {
                    store.consumeRequest(verified.copy(request = collision), now())
                }
            }
            assertArrayEquals(before, file.readBytes())
        }
        val retry = verified.copy(request = original.copy(requestId = newId, nonce = newNonce))
        reopen().use { it.consumeRequest(retry, now()) }
        reopen().use { store ->
            assertCategory(PairingStateStore.Category.REPLAY) { store.consumeRequest(retry, now()) }
            assertCategory(PairingStateStore.Category.REPLAY) {
                OfflineEnvelopeCrypto.verifyRequestAndConsume(request(), store, now())
            }
        }
    }

    @Test
    fun networkCancellationBeforeOrAfterPublicationRetainsExactRequestConsumption() {
        for (published in listOf(false, true)) {
            val root = temporary.newFolder()
            val record = record()
            val state = UnwrapOperationState<java.util.UUID> { it }
            val worker = java.util.UUID.randomUUID()
            val authorization = java.util.UUID.randomUUID()
            state.wifiToken = worker
            var observer: WifiNetworkObservation.Observer<String>? = null
            val queue = mutableListOf<() -> Unit>()
            val monitor = WifiNetworkObservation<String>(
                { _, action -> queue += action },
                { observer = it; {} },
                { ready ->
                    if (!ready) {
                        state.wifiToken = null
                        state.cancelMatching { true }
                    }
                },
            )
            monitor.start()
            observer!!.properties("wifi", "address")
            queue.removeAt(0)()
            state.wifiToken = worker
            PairingStateStore.createAt(root, record, now(), 2, JvmDurableFileOperations).use {
                OfflineEnvelopeCrypto.verifyRequestAndConsume(request(), it, now())
            }
            if (published) org.junit.Assert.assertTrue(state.publishWifi(worker, authorization) {})
            observer!!.lost("wifi")
            queue.removeAt(0)() // actual observation callback invalidates ownership
            org.junit.Assert.assertFalse(state.publishWifi(worker, authorization) {})
            org.junit.Assert.assertNull(state.beginResponse(authorization))
            observer!!.properties("wifi", "address")
            queue.removeAt(0)()
            PairingStateStore.openAt(root, record.desktopId, record.identityId, JvmDurableFileOperations).use {
                assertCategory(PairingStateStore.Category.REPLAY) {
                    OfflineEnvelopeCrypto.verifyRequestAndConsume(request(), it, now() + 1)
                }
            }
            monitor.close()
        }
    }

    @Test
    fun watcherFailureKeepsWorkerOwnershipAndConsumedRequestAcrossRestart() {
        val root = temporary.newFolder()
        val record = record()
        val state = UnwrapOperationState<java.util.UUID> { it }
        val worker = java.util.UUID.randomUUID()
        val authorization = java.util.UUID.randomUUID()
        state.wifiToken = worker
        PairingStateStore.createAt(root, record, now(), 2, JvmDurableFileOperations).use {
            OfflineEnvelopeCrypto.verifyRequestAndConsume(request(), it, now())
        }
        assertThrows(java.io.IOException::class.java) {
            state.publishWifi(worker, authorization) { throw java.io.IOException() }
        }
        assertEquals(worker, state.wifiToken)
        org.junit.Assert.assertNull(state.pending)
        org.junit.Assert.assertNull(state.beginResponse(authorization))
        state.wifiToken = null
        PairingStateStore.openAt(root, record.desktopId, record.identityId, JvmDurableFileOperations).use {
            assertCategory(PairingStateStore.Category.REPLAY) {
                OfflineEnvelopeCrypto.verifyRequestAndConsume(request(), it, now() + 1)
            }
        }
        val retry = java.util.UUID.randomUUID()
        state.wifiToken = retry
        org.junit.Assert.assertTrue(state.publishWifi(retry, java.util.UUID.randomUUID()) {})
        org.junit.Assert.assertNull(state.takePending(authorization))
    }

    @Test
    fun malformedOrWrongDeviceRequestDoesNotConsumeTheValidRequest() {
        val root = temporary.newFolder()
        val record = record()
        val other = record.copy(desktopId = ByteArray(16) { 42 })
        PairingStateStore.createAt(root, other, now(), 2, JvmDurableFileOperations).use {
            assertThrows(OfflineEnvelopeCrypto.ProtocolException::class.java) {
                OfflineEnvelopeCrypto.verifyRequestAndConsume(request(), it, now())
            }
        }
        PairingStateStore.createAt(root, record, now(), 2, JvmDurableFileOperations).use {
            assertThrows(OfflineEnvelopeCrypto.ProtocolException::class.java) {
                OfflineEnvelopeCrypto.verifyRequestAndConsume(request().copyOf(12), it, now())
            }
            OfflineEnvelopeCrypto.verifyRequestAndConsume(request(), it, now())
        }
    }

    @Test
    fun rejectedInputCannotOwnOrReplaceTheLastStreamResult() {
        for (route in listOf(RequestTransport.WIFI, RequestTransport.USB)) {
            for (priorError in listOf(null, "user_cancelled")) {
                val root = temporary.newFolder()
                val state = UnwrapOperationState<UUID> { it }
                var updates = 0
                val feedback = RuntimeFeedback { updates++ }
                fun finishFailure(token: UUID, error: String, at: Long) {
                    state.takePending(token)?.let { feedback.finish(route, error, at) }
                }

                feedback.finish(route, priorError, now() - 60)
                val expected = requireNotNull(feedback.lastRequest)
                PairingStateStore.createAt(root, record(), now(), 2, JvmDurableFileOperations).use { store ->
                    // Component boundary only. The Android listener and native prompt run on device.
                    val file = stateFiles(root).single()
                    val before = file.readBytes()
                    for ((input, at) in listOf(request().copyOf(12) to now(), request() to expires() + 1)) {
                        val worker = UUID.randomUUID()
                        assertThrows(OfflineEnvelopeCrypto.ProtocolException::class.java) {
                            OfflineEnvelopeCrypto.requestScope(input)
                            OfflineEnvelopeCrypto.verifyRequestAndConsume(input, store, at)
                            state.pending = worker
                        }
                        // Even a late completion for this worker must have no effect.
                        finishFailure(worker, "authentication_failed", at)
                        assertNull(state.pending)
                        assertNull(state.response)
                        assertArrayEquals(before, file.readBytes())
                        assertEquals(expected, feedback.lastRequest)
                        assertEquals(1, updates)
                    }
                }
                // A new owner can still update feedback through the same completion gate.
                val next = UUID.randomUUID()
                state.pending = next
                finishFailure(next, "user_cancelled", expires() + 2)
                assertEquals(RuntimeFeedback.Result(route.wireName, "cancelled", expires() + 2), feedback.lastRequest)
                assertEquals(2, updates)
            }
        }
    }

    @Test
    fun verifiesBeforeConsumptionAndFailsClosedOnCapacityAndClockRollback() {
        val root = temporary.newFolder("policy")
        val record = record()
        val store = PairingStateStore.createAt(root, record, now(), 1, JvmDurableFileOperations)
        val modified = request().also { it[it.lastIndex] = (it.last().toInt() xor 1).toByte() }
        assertThrows(OfflineEnvelopeCrypto.ProtocolException::class.java) {
            OfflineEnvelopeCrypto.verifyRequestAndConsume(modified, store, now())
        }
        val verified = OfflineEnvelopeCrypto.verifyRequestAndConsume(request(), store, now())

        val another = verified.copy(
            request = verified.request.copy(
                requestId = ByteArray(16) { 0x71 },
                nonce = ByteArray(32) { 0x72 },
                expiresAtUnix = expires() - 1,
            ),
        )
        assertCategory(PairingStateStore.Category.CAPACITY) {
            store.consumeRequest(another, now())
        }
        assertCategory(PairingStateStore.Category.CLOCK_ROLLBACK) {
            store.consumeRequest(another, now() - 1)
        }

        val afterExpiry = another.copy(
            request = another.request.copy(expiresAtUnix = expires() + 301),
        )
        store.consumeRequest(afterExpiry, expires() + 1)
        store.close()
    }

    @Test
    fun extremeTimeConsumptionSurvivesRestartAndInvalidTimeDoesNotWrite() {
        val root = temporary.newFolder("extreme-time")
        val record = record()
        // Signature verification is covered separately; exercise the durable store boundary here.
        val verified = OfflineEnvelopeCrypto.verifyRequest(
            request(), record.desktopId, record.identityId,
            TaggedRecipientCrypto.decodeCompressed(record.desktopSigningPublicKey), now(),
        )
        val maximum = verified.copy(request = verified.request.copy(expiresAtUnix = Long.MAX_VALUE))
        PairingStateStore.createAt(root, record, now(), 2, JvmDurableFileOperations).use { store ->
            val before = stateFiles(root).single().readBytes()
            assertCategory(PairingStateStore.Category.EXPIRED) { store.consumeRequest(maximum, -1) }
            assertCategory(PairingStateStore.Category.LIFETIME) {
                store.consumeRequest(maximum, Long.MAX_VALUE - 301)
            }
            assertArrayEquals(before, stateFiles(root).single().readBytes())
            store.consumeRequest(maximum, Long.MAX_VALUE - 300)
        }
        PairingStateStore.openAt(root, record.desktopId, record.identityId, JvmDurableFileOperations).use { store ->
            assertCategory(PairingStateStore.Category.REPLAY) { store.consumeRequest(maximum, Long.MAX_VALUE) }
            val another = maximum.copy(request = maximum.request.copy(
                requestId = ByteArray(16) { 0x71 }, nonce = ByteArray(32) { 0x72 },
            ))
            store.consumeRequest(another, Long.MAX_VALUE)
        }
        PairingStateStore.openAt(root, record.desktopId, record.identityId, JvmDurableFileOperations).use { store ->
            val another = maximum.copy(request = maximum.request.copy(
                requestId = ByteArray(16) { 0x73 }, nonce = ByteArray(32) { 0x74 },
            ))
            assertCategory(PairingStateStore.Category.CLOCK_ROLLBACK) {
                store.consumeRequest(another, Long.MAX_VALUE - 1)
            }
        }
    }

    @Test
    fun rejectsSwappedCorruptNonCanonicalAndNonPrivateState() {
        val root = temporary.newFolder("malformed")
        val first = record()
        val second = first.copy(
            desktopId = ByteArray(16) { 0x66 },
            offerDigest = ByteArray(32) { 0x67 },
            transcriptFingerprint = ByteArray(32) { 0x68 },
        )
        PairingStateStore.createAt(root, first, now(), 2, JvmDurableFileOperations).close()
        val firstFile = stateFiles(root).single()
        PairingStateStore.createAt(root, second, now(), 2, JvmDurableFileOperations).close()
        val files = stateFiles(root)
        val secondFile = files.single { it != firstFile }
        val temporarySwap = File(root, "swap.tmp")
        Files.move(firstFile.toPath(), temporarySwap.toPath(), StandardCopyOption.ATOMIC_MOVE)
        Files.move(secondFile.toPath(), firstFile.toPath(), StandardCopyOption.ATOMIC_MOVE)
        Files.move(temporarySwap.toPath(), secondFile.toPath(), StandardCopyOption.ATOMIC_MOVE)
        assertCategory(PairingStateStore.Category.WRONG_SCOPE) {
            PairingStateStore.openAt(root, first.desktopId, first.identityId, JvmDurableFileOperations)
        }

        Files.move(secondFile.toPath(), firstFile.toPath(), StandardCopyOption.ATOMIC_MOVE, StandardCopyOption.REPLACE_EXISTING)
        firstFile.appendBytes(byteArrayOf(0))
        assertCategory(PairingStateStore.Category.MALFORMED) {
            PairingStateStore.openAt(root, first.desktopId, first.identityId, JvmDurableFileOperations)
        }

        firstFile.writeBytes(byteArrayOf(0x80.toByte()))
        JvmDurableFileOperations.makeNonPrivateForTest(firstFile)
        assertCategory(PairingStateStore.Category.STORAGE) {
            PairingStateStore.openAt(root, first.desktopId, first.identityId, JvmDurableFileOperations)
        }
    }

    @Test
    fun rejectsVersionOnePairingStateWithoutMigration() {
        val root = temporary.newFolder("old-version")
        val record = record()
        PairingStateStore.createAt(root, record, now(), 2, JvmDurableFileOperations).close()
        val stateFile = stateFiles(root).single()
        val encoded = stateFile.readBytes()
        assertEquals(2, encoded[1].toInt())
        encoded[1] = 1
        stateFile.writeBytes(encoded)
        assertCategory(PairingStateStore.Category.MALFORMED) {
            PairingStateStore.openAt(root, record.desktopId, record.identityId, JvmDurableFileOperations)
        }
    }

    @Test
    fun rejectsTextualPairingStateVersion() {
        val root = temporary.newFolder("text-version")
        val record = record()
        PairingStateStore.createAt(root, record, now(), 2, JvmDurableFileOperations).close()
        val stateFile = stateFiles(root).single()
        val node = cbor.readTree(stateFile.readBytes()) as ArrayNode
        node.set(0, "2")
        stateFile.writeBytes(cbor.writeValueAsBytes(node))

        assertCategory(PairingStateStore.Category.MALFORMED) {
            PairingStateStore.openAt(root, record.desktopId, record.identityId, JvmDurableFileOperations)
        }
    }

    @Test
    fun rejectsSymlinkBeforeOpeningLockFile() {
        val root = temporary.newFolder("symlink-lock")
        val record = record()
        PairingStateStore.createAt(root, record, now(), 2, JvmDurableFileOperations).close()
        val lockFile = requireNotNull(root.listFiles()).single { it.name.endsWith(".lock") }
        val target = File(root, "unrelated")
        target.writeText("unchanged")
        Files.delete(lockFile.toPath())
        JvmDurableFileOperations.makeSymlinkForTest(lockFile, target)

        assertCategory(PairingStateStore.Category.STORAGE) {
            PairingStateStore.openAt(root, record.desktopId, record.identityId, JvmDurableFileOperations)
        }
        assertEquals("unchanged", target.readText())
    }

    @Test
    fun writeFailurePoisonsStoreWithoutConsumingRequest() {
        val root = temporary.newFolder("failure")
        val record = record()
        val operations = FailingOperations()
        val store = PairingStateStore.createAt(root, record, now(), 1, operations)
        operations.failReplace = true
        assertCategory(PairingStateStore.Category.STORAGE) {
            OfflineEnvelopeCrypto.verifyRequestAndConsume(request(), store, now())
        }
        operations.failReplace = false
        assertCategory(PairingStateStore.Category.STORAGE) {
            OfflineEnvelopeCrypto.verifyRequestAndConsume(request(), store, now())
        }
        store.close()

        val reopened = PairingStateStore.openAt(
            root,
            record.desktopId,
            record.identityId,
            JvmDurableFileOperations,
        )
        OfflineEnvelopeCrypto.verifyRequestAndConsume(request(), reopened, now())
        reopened.close()
    }

    @Test
    fun rejectsInvalidRecordAndExistingScope() {
        val root = temporary.newFolder("record")
        val record = record()
        assertCategory(PairingStateStore.Category.MALFORMED) {
            PairingStateStore.createAt(
                root,
                record.copy(phoneSigningPublicKey = record.desktopSigningPublicKey.copyOf()),
                now(),
                1,
                JvmDurableFileOperations,
            )
        }
        PairingStateStore.createAt(root, record, now(), 1, JvmDurableFileOperations).close()
        assertCategory(PairingStateStore.Category.ALREADY_EXISTS) {
            PairingStateStore.createAt(root, record, now(), 1, JvmDurableFileOperations)
        }
    }

    @Test
    fun revocationFailsClosedAndDoesNotDamageAnotherPairing() {
        val root = temporary.newFolder("revoke-one")
        val first = record()
        val second = first.copy(
            desktopId = ByteArray(16) { 0x42 },
            desktopLabel = "untrusted second label",
            offerDigest = ByteArray(32) { 0x43 },
            transcriptFingerprint = ByteArray(32) { 0x44 },
        )
        PairingStateStore.createAt(root, first, now(), 2, JvmDurableFileOperations).close()
        PairingStateStore.createAt(root, second, now(), 2, JvmDurableFileOperations).close()
        val summaries = PairingStateStore.listAt(root, first.identityId, JvmDurableFileOperations)
        val firstHandle = summaries.single { it.desktopLabel == first.desktopLabel }.handle

        PairingStateStore.revokeAt(
            root,
            first.identityId,
            firstHandle,
            JvmDurableFileOperations,
        )

        assertCategory(PairingStateStore.Category.MISSING) {
            PairingStateStore.openAt(root, first.desktopId, first.identityId, JvmDurableFileOperations)
        }
        PairingStateStore.openAt(
            root,
            second.desktopId,
            second.identityId,
            JvmDurableFileOperations,
        ).close()
        assertEquals(1, PairingStateStore.listAt(root, first.identityId, JvmDurableFileOperations).size)
        assertCategory(PairingStateStore.Category.MISSING) {
            PairingStateStore.revokeAt(
                root,
                first.identityId,
                firstHandle,
                JvmDurableFileOperations,
            )
        }
    }

    @Test
    fun deletionPendingStateRejectsRequestsAndRequiresExplicitCleanup() {
        val root = temporary.newFolder("revoke-restart")
        val record = record()
        PairingStateStore.createAt(root, record, now(), 2, JvmDurableFileOperations).close()
        val state = stateFiles(root).single()
        val pending = File(root, state.name + ".deleting")
        Files.move(state.toPath(), pending.toPath(), StandardCopyOption.ATOMIC_MOVE)

        assertCategory(PairingStateStore.Category.MISSING) {
            PairingStateStore.openAt(root, record.desktopId, record.identityId, JvmDurableFileOperations)
        }
        val summary = PairingStateStore.listAt(root, record.identityId, JvmDurableFileOperations).single()
        assertEquals(true, summary.deletionPending)
        assertEquals(false, hasUsableWifiPairing(listOf(summary)))
        assertEquals(true, hasUsableWifiPairing(listOf(summary, summary.copy(deletionPending = false))))
        PairingStateStore.revokeAt(
            root,
            record.identityId,
            summary.handle,
            JvmDurableFileOperations,
        )
        assertEquals(0, PairingStateStore.listAt(root, record.identityId, JvmDurableFileOperations).size)
    }

    @Test
    fun managementRejectsMalformedAndWrongIdentityHandles() {
        val root = temporary.newFolder("revoke-wrong")
        val record = record()
        PairingStateStore.createAt(root, record, now(), 2, JvmDurableFileOperations).close()
        val handle = PairingStateStore.listAt(root, record.identityId, JvmDurableFileOperations).single().handle
        assertCategory(PairingStateStore.Category.MALFORMED) {
            PairingStateStore.revokeAt(root, record.identityId, "not-a-handle", JvmDurableFileOperations)
        }
        assertCategory(PairingStateStore.Category.MISSING) {
            PairingStateStore.revokeAt(
                root,
                ByteArray(16) { 0x7f },
                handle,
                JvmDurableFileOperations,
            )
        }
        PairingStateStore.openAt(
            root,
            record.desktopId,
            record.identityId,
            JvmDurableFileOperations,
        ).close()
    }

    private fun record(): StoredPairingRecord = StoredPairingRecord(
        desktopId = hex(pairingVector["desktop_id_hex"].asText()),
        identityId = hex(pairingVector["identity_id_hex"].asText()),
        desktopLabel = pairingVector["desktop_label"].asText(),
        recipient = pairingVector["recipient"].asText(),
        desktopSigningPublicKey = base64(pairingVector["desktop_signing_public_key_base64"].asText()),
        desktopSelectionPublicKey = base64(pairingVector["desktop_selection_public_key_base64"].asText()),
        phoneSigningPublicKey = base64(pairingVector["phone_signing_public_key_base64"].asText()),
        offerDigest = base64(pairingVector["offer_digest_base64"].asText()),
        transcriptFingerprint = base64(pairingVector["fingerprint_base64"].asText()),
    )

    private fun request(): ByteArray = base64(requestVector["signed_request_base64"].asText())
    private fun now(): Long = requestVector["now_unix"].asLong()
    private fun expires(): Long = requestVector["expires_at_unix"].asLong()

    private fun stateFiles(root: File): List<File> =
        requireNotNull(root.listFiles()).filter { it.extension == "cbor" }

    private fun assertCategory(
        expected: PairingStateStore.Category,
        action: () -> Unit,
    ) {
        assertEquals(
            expected,
            assertThrows(PairingStateStore.PairingStateException::class.java) { action() }.category,
        )
    }

    private fun base64(value: String): ByteArray = Base64.getDecoder().decode(value)
    private fun hex(value: String): ByteArray = value.chunked(2).map { it.toInt(16).toByte() }.toByteArray()
}

internal object JvmDurableFileOperations : DurableFileOperations {
    private val supportsPosixPermissions =
        FileSystems.getDefault().supportedFileAttributeViews().contains("posix")
    private val simulatedPrivateFiles = ConcurrentHashMap.newKeySet<Path>()
    private val simulatedSymlinks = ConcurrentHashMap.newKeySet<Path>()
    private val ownerDirectoryPermissions = setOf(
        PosixFilePermission.OWNER_READ,
        PosixFilePermission.OWNER_WRITE,
        PosixFilePermission.OWNER_EXECUTE,
    )
    private val ownerFilePermissions = setOf(
        PosixFilePermission.OWNER_READ,
        PosixFilePermission.OWNER_WRITE,
    )

    override fun validatePrivateDirectory(directory: File) {
        if (Files.isSymbolicLink(directory.toPath()) || !directory.isDirectory) {
            throw PairingStateStore.PairingStateException(PairingStateStore.Category.STORAGE)
        }
        if (supportsPosixPermissions) {
            Files.setPosixFilePermissions(directory.toPath(), ownerDirectoryPermissions)
        }
    }

    override fun rejectSymlinkIfPresent(file: File) {
        if (Files.isSymbolicLink(file.toPath()) || simulatedSymlinks.contains(normalized(file))) {
            throw PairingStateStore.PairingStateException(PairingStateStore.Category.STORAGE)
        }
    }

    override fun hardenFile(file: File) {
        if (supportsPosixPermissions) {
            Files.setPosixFilePermissions(file.toPath(), ownerFilePermissions)
        } else {
            simulatedPrivateFiles.add(normalized(file))
        }
    }

    override fun validatePrivateRegularFile(file: File) {
        val isPrivate = if (supportsPosixPermissions) {
            Files.getPosixFilePermissions(file.toPath()) == ownerFilePermissions
        } else {
            simulatedPrivateFiles.contains(normalized(file))
        }
        if (Files.isSymbolicLink(file.toPath()) || !Files.isRegularFile(file.toPath()) || !isPrivate) {
            throw PairingStateStore.PairingStateException(PairingStateStore.Category.STORAGE)
        }
    }

    override fun replace(source: File, target: File) {
        val sourceWasPrivate =
            !supportsPosixPermissions && simulatedPrivateFiles.remove(normalized(source))
        Files.move(
            source.toPath(),
            target.toPath(),
            StandardCopyOption.ATOMIC_MOVE,
            StandardCopyOption.REPLACE_EXISTING,
        )
        if (sourceWasPrivate) simulatedPrivateFiles.add(normalized(target))
    }

    override fun syncDirectory(directory: File) {
        if (supportsPosixPermissions) {
            FileChannel.open(directory.toPath(), StandardOpenOption.READ).use { it.force(true) }
        }
    }

    fun makeNonPrivateForTest(file: File) {
        if (supportsPosixPermissions) {
            Files.setPosixFilePermissions(
                file.toPath(),
                setOf(
                    PosixFilePermission.OWNER_READ,
                    PosixFilePermission.OWNER_WRITE,
                    PosixFilePermission.GROUP_READ,
                ),
            )
        } else {
            simulatedPrivateFiles.remove(normalized(file))
        }
    }

    fun makeSymlinkForTest(link: File, target: File) {
        if (supportsPosixPermissions) {
            Files.createSymbolicLink(link.toPath(), target.toPath())
        } else {
            link.writeText("simulated symlink")
            simulatedSymlinks.add(normalized(link))
        }
    }

    private fun normalized(file: File): Path = file.toPath().toAbsolutePath().normalize()
}

private class FailingOperations : DurableFileOperations by JvmDurableFileOperations {
    var failReplace = false

    override fun replace(source: File, target: File) {
        if (failReplace) throw java.io.IOException("injected")
        JvmDurableFileOperations.replace(source, target)
    }
}
