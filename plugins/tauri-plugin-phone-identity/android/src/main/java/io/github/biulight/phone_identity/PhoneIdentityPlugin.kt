package io.github.biulight.phone_identity

import android.app.Activity
import android.app.AlertDialog
import android.Manifest
import android.hardware.biometrics.BiometricPrompt
import android.os.Build
import android.os.CancellationSignal
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.security.keystore.KeyPermanentlyInvalidatedException
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.Permission
import app.tauri.annotation.PermissionCallback
import app.tauri.annotation.TauriPlugin
import app.tauri.PermissionState
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin
import java.security.KeyPairGenerator
import java.security.KeyPair
import java.security.MessageDigest
import java.security.PublicKey
import java.security.SecureRandom
import java.security.interfaces.ECPublicKey
import java.security.spec.ECFieldFp
import java.security.spec.ECGenParameterSpec
import java.util.UUID
import javax.crypto.KeyAgreement
import org.json.JSONArray

@InvokeArg
class RevokePairingArgs {
    lateinit var handle: String
}

@InvokeArg
class SetWifiAutoListenArgs {
    var enabled: Boolean = false
}

@InvokeArg
class PairingArgs {
    var attemptId: String? = null
    var theme: String? = null
}

@TauriPlugin(
    permissions = [Permission(strings = [Manifest.permission.CAMERA], alias = "camera")],
)
class PhoneIdentityPlugin(private val activity: Activity) : Plugin(activity) {
    private val keys = ProbeKeyStore(activity)
    private val doctor = StrongBoxDoctor(activity, keys)
    private val productionIdentity = PhoneIdentityKeyStore.production(activity)
    private val wifiAutoListenSetting = WifiAutoListenSetting.production(activity)
    private val mainHandler = Handler(Looper.getMainLooper())
    private val stateLock = Any()
    private val runtimeChanged = Runnable {
        // Events only invalidate the view. A failed listener cannot interrupt an unwrap.
        runCatching { trigger("runtimeChanged", JSObject()) }
    }
    private val feedback = RuntimeFeedback(::notifyRuntimeChanged)
    private val replayBanner = WifiReplayBanner(activity, mainHandler)
    private var runtimeRevision = 0L
    private val pairingDoctorLock = Any()
    private var active: PendingAgreement? = null
    private var activeQrScanner: NativeQrScannerController<*>? = null
    private var streamPairing: StreamPairing? = null
    private var activePairingResponse: NativePairingResponseController? = null
    private val unwrapOperations = UnwrapOperationState<PendingPhoneUnwrap> { it.token }
    private var activePhoneUnwrap: PendingPhoneUnwrap?
        get() = unwrapOperations.pending
        set(value) { unwrapOperations.pending = value }
    private val activeStreamResponse: PendingPhoneUnwrap?
        get() = unwrapOperations.response
    private var activeUnwrapResponse: NativeUnwrapResponseController? = null
    private var activeUsbSession: PhoneStreamSession? = null
    private var activeUsbToken: UUID? = null
    private var activeWifiListener: PhoneWifiListener? = null
    private var activeWifiDiscovery: WifiDiscoveryResponder? = null
    private var activeWifiSession: PhoneStreamSession? = null
    private var activeWifiToken: UUID?
        get() = unwrapOperations.wifiToken
        set(value) { unwrapOperations.wifiToken = value }
    private var wifiAutoEnabled = wifiAutoListenSetting.enabled()
    private var wifiForeground = false
    private var wifiAutoState = if (wifiAutoEnabled) WIFI_STATE_SUSPENDED else WIFI_STATE_DISABLED
        set(value) {
            if (field == value) return
            field = value
            notifyRuntimeChanged()
        }
    private var wifiAutoError: String? = null
        set(value) {
            if (field == value) return
            field = value
            notifyRuntimeChanged()
        }
    private val wifiRetry = WifiAutoListenRetryPolicy()
    private var wifiEvaluationGeneration = 0L
    private var wifiNetworkReady = false
    private val wifiNetworkMonitor = WifiNetworkMonitor(activity, mainHandler, ::wifiNetworkChanged)
    private var activeLifecycle: PendingLifecycle? = null
    private var activeProvisioning = false
    private var cameraPermissionPending = false
    private var pairingPermissionPending = false
    private var unwrapPermissionPending = false
    private val usbWakeOwner = Any()
    private val pairingConfirmation = PairingConfirmationCoordinator(
        PairingSessionFactory { signedOffer, signedResponse ->
            PairingConfirmationSession.begin(activity, signedOffer, signedResponse)
        },
    )

    init {
        UsbUnwrapWakeCoordinator.register(usbWakeOwner, ::startAutomaticUsbUnwrap)
        WifiAutoListenForegroundCoordinator.register(usbWakeOwner, ::wifiForegroundChanged)
    }

    @Command
    fun doctorCapabilities(invoke: Invoke) {
        invoke.resolve(doctor.capabilities())
    }

    @Command
    fun doctorIdentityCustody(invoke: Invoke) {
        invoke.resolve(doctor.identityCustody())
    }

    @Command
    fun doctorCreateProbe(invoke: Invoke) {
        if (!doctor.strongBiometricAvailable()) {
            invoke.resolve(ProbeKeyStore.emptyProbeReport("strong_biometric_unavailable"))
            return
        }
        invoke.resolve(keys.createProbe())
    }

    @Command
    fun doctorRunAgreement(invoke: Invoke) {
        if (!preemptPassiveWifiForLocalOperation()) {
            invoke.resolve(agreementReport(false, false, "authentication_failed"))
            return
        }
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.S || !hasKeyAgreementCryptoObject()) {
            invoke.resolve(agreementReport(false, false, "unsupported_api"))
            return
        }

        val prepared = try {
            prepareAgreement(invoke)
        } catch (_: KeyPermanentlyInvalidatedException) {
            invoke.resolve(agreementReport(false, false, "key_permanently_invalidated"))
            return
        } catch (_: Exception) {
            invoke.resolve(agreementReport(false, false, "agreement_failed"))
            return
        }

        if (prepared == null) return
        activity.runOnUiThread { showPrompt(prepared) }
    }

    @Command
    fun doctorCleanup(invoke: Invoke) {
        cancelActive("authentication_failed")
        invoke.resolve(keys.cleanup())
    }

    @Command
    fun doctorPairingStorage(invoke: Invoke) {
        invoke.resolve(synchronized(pairingDoctorLock) { runPairingStorageDoctor() })
    }

    @Command
    fun presentationLanguage(invoke: Invoke) {
        val args = invoke.parseArgs(PresentationLanguageArgs::class.java)
        val preference = activity.languagePreference(args.preference)
        invoke.resolve(JSObject().apply {
            put("preference", preference)
            put("resolved", activity.presentationLanguage(preference).tag)
        })
    }

    @Command
    fun identityStatus(invoke: Invoke) {
        invoke.resolve(identityStatusReport())
    }

    @Command
    fun provisionIdentity(invoke: Invoke) {
        if (!preemptPassiveWifiForLocalOperation()) {
            invoke.resolve(identityStatusReport("operation_active"))
            return
        }
        synchronized(stateLock) {
            if (nativeOperationActive()) {
                invoke.resolve(identityStatusReport("operation_active"))
                return
            }
            activeProvisioning = true
        }
        try {
            productionIdentity.provision()
            invoke.resolve(identityStatusReport())
        } catch (error: PhoneIdentityKeyStore.KeyStoreException) {
            invoke.resolve(identityStatusReport(keyStoreCategory(error.category)))
        } finally {
            synchronized(stateLock) { activeProvisioning = false }
        }
    }

    @Command
    fun revokePairing(invoke: Invoke) {
        val handle = try {
            invoke.parseArgs(RevokePairingArgs::class.java).handle
        } catch (_: Exception) {
            invoke.resolve(lifecycleReport(false, "ready", "malformed_request"))
            return
        }
        val provision = try {
            productionIdentity.open()
        } catch (error: PhoneIdentityKeyStore.KeyStoreException) {
            invoke.resolve(lifecycleReport(false, "unavailable", keyStoreCategory(error.category)))
            return
        }
        val pairing = try {
            PairingStateStore.list(activity, provision.public.identityId).singleOrNull {
                it.handle == handle
            } ?: throw PairingStateStore.PairingStateException(PairingStateStore.Category.MISSING)
        } catch (error: PairingStateStore.PairingStateException) {
            invoke.resolve(lifecycleReport(false, "ready", pairingCategory(error.category)))
            return
        }
        val language = activity.presentationLanguage()
        startLifecycleConfirmation(
            invoke = invoke,
            title = language.text("Revoke paired desktop?", "撤销电脑配对？"),
            message = language.text("Untrusted label: ", "名称（未经验证）：") + "${displayHint(pairing.desktopLabel)}\n\n" +
                language.text("Fingerprint: ", "配对指纹：") + "${pairing.transcriptFingerprint}\n\n" +
                language.text("Old ciphertext may require recovery and re-encryption.", "旧文件可能需要通过恢复身份解密后重新加密。"),
            positiveLabel = if (pairing.deletionPending) language.text("Finish cleanup", "完成清理") else language.text("Revoke desktop", "撤销配对"),
        ) {
            PairingStateStore.revoke(activity, provision.public.identityId, handle)
            lifecycleReport(true, "ready", null)
        }
    }

    @Command
    fun deleteIdentity(invoke: Invoke) {
        val target = deletionTarget()
        val prompt = activity.presentationLanguage().deletionPrompt(target)
        if (prompt == null) {
            invoke.resolve(lifecycleReport(false, target.state, "identity_unavailable"))
            return
        }
        startLifecycleConfirmation(
            invoke = invoke,
            title = prompt.title,
            message = prompt.message,
            positiveLabel = prompt.action,
            state = target.state,
        ) {
            // The native status was read before reserving the confirmation operation.
            if (deletionTarget() != target) {
                return@startLifecycleConfirmation lifecycleReport(false, "unavailable", "identity_unavailable")
            }
            productionIdentity.deleteIdentity()
            synchronized(stateLock) { feedback.clear() }
            lifecycleReport(true, "not_configured", null)
        }
    }

    private fun deletionTarget(): IdentityDeletionTarget {
        val status = identityStatusReport()
        val handles = status.optJSONArray("pairedDesktops")?.let { desktops ->
            List(desktops.length()) { desktops.getJSONObject(it).getString("handle") }
        }
        return IdentityDeletionTarget(status.optString("state"), status.opt("publicRecipient") as? String, handles)
    }

    @Command
    fun scanPairingOffer(invoke: Invoke) {
        if (!preemptPassiveWifiForLocalOperation()) {
            invoke.resolve(pairingOfferScanReport(false, false, null, null, 0, "scan_active"))
            return
        }
        val granted = getPermissionState("camera") == PermissionState.GRANTED
        synchronized(stateLock) {
            if (nativeOperationActive()) {
                invoke.resolve(pairingOfferScanReport(false, false, null, null, 0, "scan_active"))
                return
            }
            cameraPermissionPending = !granted
        }
        if (granted) {
            activity.runOnUiThread { startPairingOfferScanner(invoke) }
        } else {
            requestPermissionForAlias("camera", invoke, "cameraPermissionGranted")
        }
    }

    @Command
    fun pairPhone(invoke: Invoke) {
        if (!preemptPassiveWifiForLocalOperation()) {
            invoke.resolve(phonePairingReport(false, null, null, "pairing_active"))
            return
        }
        val granted = getPermissionState("camera") == PermissionState.GRANTED
        synchronized(stateLock) {
            if (nativeOperationActive()) {
                invoke.resolve(phonePairingReport(false, null, null, "pairing_active"))
                return
            }
            pairingPermissionPending = !granted
        }
        if (granted) {
            activity.runOnUiThread { startPhonePairingScanner(invoke) }
        } else {
            requestPermissionForAlias("camera", invoke, "pairingCameraPermissionGranted")
        }
    }

    @Command
    fun unwrapPhone(invoke: Invoke) {
        if (!preemptPassiveWifiForLocalOperation()) {
            invoke.resolve(phoneUnwrapReport(false, false, null, "unwrap_active"))
            return
        }
        val granted = getPermissionState("camera") == PermissionState.GRANTED
        synchronized(stateLock) {
            if (nativeOperationActive()) {
                invoke.resolve(phoneUnwrapReport(false, false, null, "unwrap_active"))
                return
            }
            unwrapPermissionPending = !granted
        }
        if (granted) {
            activity.runOnUiThread { startPhoneUnwrapScanner(invoke) }
        } else {
            requestPermissionForAlias("camera", invoke, "unwrapCameraPermissionGranted")
        }
    }

    @Command
    fun pairPhoneUsb(invoke: Invoke) = startStreamPairing(invoke, wifi = false)

    @Command
    fun pairPhoneWifi(invoke: Invoke) = startStreamPairing(invoke, wifi = true)

    @Command
    fun cancelPairing(invoke: Invoke) {
        val id = runCatching { invoke.parseArgs(PairingArgs::class.java).attemptId }.getOrNull()
        val cancelled = synchronized(stateLock) { streamPairing?.cancelFromUi(id) == true }
        invoke.resolve(JSObject().apply { put("cancelled", cancelled) })
    }

    private fun startStreamPairing(invoke: Invoke, wifi: Boolean) {
        val args = try {
            invoke.parseArgs(PairingArgs::class.java)
        } catch (_: Exception) {
            invoke.resolve(phonePairingReport(false, null, null, "malformed_request"))
            return
        }
        val attempt = StreamPairing(wifi, args.attemptId)
        if (!preemptPassiveWifiForLocalOperation()) {
            invoke.resolve(phonePairingReport(false, null, null, "pairing_active"))
            return
        }
        synchronized(stateLock) {
            if (nativeOperationActive() || !wifiForeground) {
                invoke.resolve(phonePairingReport(false, null, null, "pairing_active"))
                return
            }
            streamPairing = attempt
        }
        Thread({ runStreamPairing(attempt, invoke) }, "phone-stream-pairing").start()
    }

    @Command
    fun setWifiAutoListen(invoke: Invoke) {
        val enabled = try {
            invoke.parseArgs(SetWifiAutoListenArgs::class.java).enabled
        } catch (_: Exception) {
            invoke.resolve(wifiAutoListenStatusReport("malformed_request"))
            return
        }
        try {
            wifiAutoListenSetting.setEnabled(enabled)
        } catch (_: Exception) {
            invoke.resolve(wifiAutoListenStatusReport("wifi_setting_unavailable"))
            return
        }
        synchronized(stateLock) {
            wifiAutoEnabled = enabled
            wifiAutoError = null
            wifiEvaluationGeneration += 1
            if (!enabled) wifiAutoState = WIFI_STATE_DISABLED
        }
        if (enabled) {
            scheduleWifiAutoEvaluation(0)
        } else {
            stopWifiAutoOperation("user_cancelled", includePendingAuthorization = true)
        }
        invoke.resolve(wifiAutoListenStatusReport())
    }

    @Command
    fun wifiAutoListenStatus(invoke: Invoke) {
        invoke.resolve(wifiAutoListenStatusReport())
    }

    private fun notifyRuntimeChanged() {
        mainHandler.removeCallbacks(runtimeChanged)
        mainHandler.post(runtimeChanged)
    }

    @Command
    fun runtimeStatus(invoke: Invoke) {
        val snapshot = synchronized(stateLock) {
            val active = activePhoneUnwrap ?: activeStreamResponse
            val request = active?.deadlineUnixMs?.let { deadline ->
                active.presentation(if (active === activeStreamResponse) "sending_response" else "verifying", deadline)
            } ?: activeUnwrapResponse?.current
            JSObject().apply {
                put("revision", ++runtimeRevision)
                put("wifi", wifiAutoListenStatusReport())
                put("currentRequest", request?.let {
                    JSObject().apply {
                        put("transport", it.transport.wireName)
                        put("desktopLabel", it.desktopLabel)
                        put("requestFingerprint", it.requestFingerprint)
                        put("phase", it.phase)
                        put("deadlineUnixMs", it.deadlineUnixMs)
                    }
                })
                put("lastRequest", feedback.lastRequest?.let {
                    JSObject().apply {
                        put("transport", it.transport)
                        put("outcome", it.outcome)
                        put("finishedAtUnix", it.finishedAtUnix)
                    }
                })
            }
        }
        invoke.resolve(snapshot)
    }

    private fun startAutomaticUsbUnwrap(): Boolean {
        if (!preemptPassiveWifiForLocalOperation()) return false
        val token = UUID.randomUUID()
        synchronized(stateLock) {
            if (nativeOperationActive()) {
                return false
            }
            activeUsbToken = token
        }
        Thread({ runUsbUnwrap(token, null) }, "phone-adb-unwrap").start()
        return true
    }

    @PermissionCallback
    fun cameraPermissionGranted(invoke: Invoke) {
        synchronized(stateLock) { cameraPermissionPending = false }
        if (getPermissionState("camera") == PermissionState.GRANTED) {
            activity.runOnUiThread { startPairingOfferScanner(invoke) }
        } else {
            invoke.resolve(
                pairingOfferScanReport(false, false, null, null, 0, "camera_permission_denied"),
            )
        }
    }

    @PermissionCallback
    fun pairingCameraPermissionGranted(invoke: Invoke) {
        synchronized(stateLock) { pairingPermissionPending = false }
        if (getPermissionState("camera") == PermissionState.GRANTED) {
            activity.runOnUiThread { startPhonePairingScanner(invoke) }
        } else {
            invoke.resolve(phonePairingReport(false, null, null, "camera_permission_denied"))
        }
    }

    @PermissionCallback
    fun unwrapCameraPermissionGranted(invoke: Invoke) {
        synchronized(stateLock) { unwrapPermissionPending = false }
        if (getPermissionState("camera") == PermissionState.GRANTED) {
            activity.runOnUiThread { startPhoneUnwrapScanner(invoke) }
        } else {
            invoke.resolve(phoneUnwrapReport(false, false, null, "camera_permission_denied"))
        }
    }

    override fun onStop() {
        synchronized(stateLock) {
            wifiForeground = false
            wifiEvaluationGeneration += 1
            if (wifiAutoEnabled) wifiAutoState = WIFI_STATE_SUSPENDED
        }
        wifiNetworkMonitor.close()
        UsbUnwrapWakeCoordinator.clearPending()
        cancelActive("authentication_failed")
        synchronized(stateLock) { streamPairing?.cancel("lifecycle_cancelled") }
        cancelPendingPairing()
        cancelQrScanner()
        cancelPairingResponse()
        cancelUsbSession()
        stopWifiAutoOperation("left_foreground", includePendingAuthorization = true)
        cancelPhoneUnwrap("authentication_failed")
        cancelUnwrapResponse()
        cancelLifecycle()
    }

    override fun onDestroy(activity: androidx.appcompat.app.AppCompatActivity) {
        synchronized(stateLock) { wifiForeground = false }
        wifiNetworkMonitor.close()
        UsbUnwrapWakeCoordinator.unregister(usbWakeOwner)
        WifiAutoListenForegroundCoordinator.unregister(usbWakeOwner)
        cancelActive("authentication_failed")
        synchronized(stateLock) { streamPairing?.cancel("lifecycle_cancelled") }
        cancelPendingPairing()
        cancelQrScanner()
        cancelPairingResponse()
        cancelUsbSession()
        stopWifiAutoOperation("left_foreground", includePendingAuthorization = true)
        mainHandler.removeCallbacks(runtimeChanged)
        cancelPhoneUnwrap("authentication_failed")
        cancelUnwrapResponse()
        cancelLifecycle()
    }

    private fun startPairingOfferScanner(invoke: Invoke) {
        synchronized(stateLock) {
            if (nativeOperationActive()) {
                invoke.resolve(pairingOfferScanReport(false, false, null, null, 0, "scan_active"))
                return
            }
            activeQrScanner = NativeQrScannerController(
                activity,
                CompletedQrMessageVerifier(::verifyPairingOfferForScan),
                onComplete = { display, framesAccepted ->
                    synchronized(stateLock) { activeQrScanner = null }
                    invoke.resolve(
                        pairingOfferScanReport(
                            true,
                            true,
                            display.desktopLabel,
                            display.offerFingerprint,
                            framesAccepted,
                            null,
                        ),
                    )
                },
                onFailure = { category ->
                    synchronized(stateLock) { activeQrScanner = null }
                    invoke.resolve(pairingOfferScanReport(true, false, null, null, 0, category))
                },
            )
            activeQrScanner?.start()
        }
    }

    private fun cancelQrScanner() {
        val scanner = synchronized(stateLock) {
            activeQrScanner.also { activeQrScanner = null }
        }
        scanner?.interruptForLifecycle()
    }

    private fun startPhonePairingScanner(invoke: Invoke) {
        synchronized(stateLock) {
            if (nativeOperationActive()) {
                invoke.resolve(phonePairingReport(false, null, null, "pairing_active"))
                return
            }
            activeQrScanner = NativeQrScannerController(
                activity,
                CompletedQrMessageVerifier(::preparePhonePairing),
                onComplete = { prepared, _ ->
                    synchronized(stateLock) { activeQrScanner = null }
                    showPairingResponse(prepared, invoke)
                },
                onFailure = { category ->
                    synchronized(stateLock) { activeQrScanner = null }
                    cancelPendingPairing()
                    invoke.resolve(phonePairingReport(false, null, null, category))
                },
            )
            activeQrScanner?.start()
        }
    }

    private fun runStreamPairing(attempt: StreamPairing, invoke: Invoke) {
        val failure = if (attempt.wifi) WIFI_TRANSPORT_FAILURE else "usb_transport_failed"
        var request: ByteArray? = null
        var category = failure
        val prepared = try {
            val session = if (attempt.wifi) {
                val (listener, discovery) = startWifiPairingEndpoints()
                discovery.use {
                    attempt.own(listener)
                    attempt.own(discovery)
                    attempt.own(listener.accept(PhoneStreamSession.Purpose.PAIRING))
                }
            } else {
                PhoneStreamSession.connectUsb(PhoneStreamSession.Purpose.PAIRING) { attempt.own(it) }
            }
            request = session.receiveRequest()
            preparePhonePairingStream(request, session)
        } catch (_: WifiListenerTimeoutException) {
            category = "pairing_timeout"
            null
        } catch (_: Exception) {
            null
        } finally {
            request?.fill(0)
        }
        activity.runOnUiThread {
            synchronized(stateLock) {
                if (streamPairing !== attempt) return@runOnUiThread
                val completed = attempt.finish()
                streamPairing = null
                if (completed && prepared != null && wifiForeground) {
                    showPairingResponse(prepared, invoke)
                    return@runOnUiThread
                }
                cancelPendingPairing()
            }
            scheduleWifiAutoEvaluation(0)
            invoke.resolve(phonePairingReport(false, null, null, attempt.cancellation ?: category))
        }
    }

    private fun startWifiPairingEndpoints(): Pair<PhoneWifiListener, WifiDiscoveryResponder> {
        // A foreground auto-listener may leave the fixed local ports briefly unavailable while
        // its worker unwinds. This bounded handoff happens before discovery answers or an offer is
        // received; it never retries, replays, or switches a protocol session.
        repeat(WIFI_LOCAL_HANDOFF_ATTEMPTS) { attempt ->
            var listener: PhoneWifiListener? = null
            var discovery: WifiDiscoveryResponder? = null
            try {
                listener = PhoneWifiListener.start()
                discovery = WifiDiscoveryResponder.start(activity, PhoneStreamSession.Purpose.PAIRING, listener::close) { query ->
                    WifiDiscoveryCodec.responsePrefix(query)
                }
                return listener to discovery
            } catch (error: Exception) {
                listener?.close()
                discovery?.close()
                if (attempt == WIFI_LOCAL_HANDOFF_ATTEMPTS - 1) {
                    throw StreamTransportException(error)
                }
                try {
                    Thread.sleep(WIFI_LOCAL_HANDOFF_RETRY_MILLIS)
                } catch (interrupted: InterruptedException) {
                    Thread.currentThread().interrupt()
                    throw StreamTransportException(interrupted)
                }
            }
        }
        throw StreamTransportException()
    }

    private fun preparePhonePairingStream(
        message: ByteArray,
        session: PhoneStreamSession,
    ): PreparedPhonePairing {
        try {
            productionIdentity.open()
        } catch (error: PhoneIdentityKeyStore.KeyStoreException) {
            if (error.category != PhoneIdentityKeyStore.Category.MISSING) throw error
            productionIdentity.provision()
        }
        val signedResponse = productionIdentity.createPairingResponse(message)
        return try {
            val display = pairingConfirmation.begin(message, signedResponse)
            session.sendResponse(signedResponse)
            PreparedPhonePairing(display, emptyList())
        } finally {
            signedResponse.fill(0)
        }
    }

    private fun preparePhonePairing(message: ByteArray): PreparedPhonePairing {
        try {
            productionIdentity.open()
        } catch (error: PhoneIdentityKeyStore.KeyStoreException) {
            if (error.category != PhoneIdentityKeyStore.Category.MISSING) throw error
            productionIdentity.provision()
        }
        val signedResponse = productionIdentity.createPairingResponse(message)
        return try {
            val display = pairingConfirmation.begin(message, signedResponse)
            PreparedPhonePairing(
                display,
                QrFraming.fragment(signedResponse, RESPONSE_QR_CHUNK_BYTES).also { check(it.isNotEmpty()) },
            )
        } finally {
            signedResponse.fill(0)
        }
    }

    private fun showPairingResponse(prepared: PreparedPhonePairing, invoke: Invoke) {
        synchronized(stateLock) {
            if (!wifiForeground) {
                cancelPendingPairing()
                invoke.resolve(phonePairingReport(false, null, null, "lifecycle_cancelled"))
                return
            }
            val theme = runCatching { invoke.parseArgs(PairingArgs::class.java).theme }.getOrNull()
            activePairingResponse = NativePairingResponseController(
                activity,
                prepared,
                theme,
                pairingConfirmation,
                onComplete = { committed ->
                    synchronized(stateLock) { activePairingResponse = null }
                    // The confirmation dialog has reached a terminal state. Re-arm the passive
                    // listener now instead of leaving the main screen suspended until the next
                    // periodic foreground-operation check.
                    scheduleWifiAutoEvaluation(0)
                    invoke.resolve(
                        phonePairingReport(
                            true,
                            committed.desktopLabel,
                            committed.transcriptFingerprint,
                            null,
                        ),
                    )
                },
                onFailure = { category ->
                    synchronized(stateLock) { activePairingResponse = null }
                    scheduleWifiAutoEvaluation(0)
                    invoke.resolve(phonePairingReport(false, null, null, category))
                },
            )
            activePairingResponse?.start()
        }
    }

    private fun cancelPairingResponse() {
        val controller = synchronized(stateLock) {
            activePairingResponse.also { activePairingResponse = null }
        }
        controller?.cancel()
    }

    private fun startPhoneUnwrapScanner(invoke: Invoke) {
        synchronized(stateLock) {
            if (nativeOperationActive()) {
                invoke.resolve(phoneUnwrapReport(false, false, null, "unwrap_active"))
                return
            }
            activeQrScanner = NativeQrScannerController(
                activity,
                CompletedQrMessageVerifier { preparePhoneUnwrap(it, RequestTransport.QR) },
                onComplete = { pending, _ ->
                    pending.invoke = invoke
                    synchronized(stateLock) {
                        activeQrScanner = null
                        activePhoneUnwrap = pending
                    }
                    showPhoneUnwrapPrompt(pending, invoke)
                },
                onFailure = { category ->
                    synchronized(stateLock) { activeQrScanner = null }
                    invoke.resolve(phoneUnwrapReport(false, false, null, category))
                },
            )
            activeQrScanner?.start()
        }
    }

    private fun runUsbUnwrap(token: UUID, invoke: Invoke?) {
        var session: PhoneStreamSession? = null
        var request: ByteArray? = null
        try {
            session = PhoneStreamSession.connectUsb(PhoneStreamSession.Purpose.UNWRAP)
            synchronized(stateLock) {
                if (activeUsbToken != token) throw StreamTransportException()
                activeUsbSession = session
            }
            request = session.receiveRequest()
            val pending = preparePhoneUnwrap(request, RequestTransport.USB, session)
            pending.invoke = invoke
            synchronized(stateLock) {
                if (activeUsbToken != token) throw StreamTransportException()
                queueStreamPrompt(pending)
                activeUsbToken = null
                activeUsbSession = null
                activePhoneUnwrap = pending
            }
        } catch (_: Exception) {
            synchronized(stateLock) {
                if (activeUsbToken == token) activeUsbToken = null
                if (activeUsbSession === session) activeUsbSession = null
            }
            session?.close()
            invoke?.resolve(phoneUnwrapReport(false, false, null, "usb_transport_failed"))
        } finally {
            request?.fill(0)
        }
    }

    // Called under stateLock. Both callbacks check ownership after publication, and a
    // failed watcher or UI handoff leaves the worker responsible for closing the session.
    private fun queueStreamPrompt(pending: PendingPhoneUnwrap) {
        val error = checkNotNull(pending.streamFailureCategory)
        checkNotNull(pending.streamSession).watchPeerDisconnect {
            mainHandler.post { finishPhoneUnwrap(pending.token, pending.invoke, error, true) }
        }
        check(mainHandler.post { showPhoneUnwrapPrompt(pending, pending.invoke) })
    }

    private fun runWifiAutoUnwrap(token: UUID) {
        var listeningSince: Long? = null
        var listener: PhoneWifiListener? = null
        var discovery: WifiDiscoveryResponder? = null
        var session: PhoneStreamSession? = null
        var request: ByteArray? = null
        try {
            // The passive foreground listener is closed by lifecycle/cancellation. An infinite
            // accept avoids a discovery outage every time a bounded one-shot accept would expire.
            listener = PhoneWifiListener.start(acceptTimeoutMs = 0)
            discovery = WifiDiscoveryResponder.start(activity, PhoneStreamSession.Purpose.UNWRAP, listener::close) { query ->
                wifiUnwrapDiscoveryResponse(query)
            }
            synchronized(stateLock) {
                if (activeWifiToken != token) throw StreamTransportException()
                activeWifiListener = listener
                activeWifiDiscovery = discovery
                listeningSince = SystemClock.elapsedRealtime()
                wifiAutoState = WIFI_STATE_LISTENING
                wifiAutoError = null
            }
            session = listener.acceptUnwrap()
            synchronized(stateLock) {
                if (activeWifiToken != token) throw StreamTransportException()
                replayBanner.clear()
                if (activeWifiListener === listener) activeWifiListener = null
                activeWifiSession = session
                // A bind alone does not prove that discovery can receive packets.
                wifiRetry.reset()
                wifiAutoState = WIFI_STATE_HANDLING_REQUEST
            }
            discovery.close()
            synchronized(stateLock) {
                if (activeWifiDiscovery === discovery) activeWifiDiscovery = null
            }
            discovery = null
            listener = null
            request = session.receiveRequest()
            val pending = preparePhoneUnwrap(request, RequestTransport.WIFI, session)
            synchronized(stateLock) {
                val published = unwrapOperations.publishWifi(token, pending) {
                    queueStreamPrompt(pending)
                }
                if (!published) throw StreamTransportException()
                activeWifiSession = null
            }
        } catch (error: Exception) {
            val listeningMillis = listeningSince?.let { SystemClock.elapsedRealtime() - it } ?: 0L
            val retryGeneration = synchronized(stateLock) {
                if (activeWifiToken != token) {
                    null
                } else {
                    activeWifiToken = null
                    if (activeWifiListener === listener) activeWifiListener = null
                    if (activeWifiDiscovery === discovery) activeWifiDiscovery = null
                    if (activeWifiSession === session) activeWifiSession = null
                    wifiAutoState = WIFI_STATE_SUSPENDED
                    wifiAutoError = if (error is WifiListenerTimeoutException) {
                        null
                    } else {
                        WIFI_TRANSPORT_FAILURE
                    }
                    wifiEvaluationGeneration
                }
            }
            listener?.close()
            discovery?.close()
            val notice = session?.closeFailedWifiUnwrap(error, request, SystemClock.elapsedRealtime())
            synchronized(stateLock) {
                if (notice != null && retryGeneration == wifiEvaluationGeneration && wifiForeground && wifiAutoEnabled) {
                    replayBanner.show(notice) {
                        synchronized(stateLock) { wifiForeground && wifiAutoEnabled && activeWifiSession == null }
                    }
                }
                wifiRetry.scheduleAfterFailure(
                    retryGeneration, wifiEvaluationGeneration,
                    bindFailed = session == null && error !is WifiListenerTimeoutException,
                    listeningMillis = listeningMillis,
                    schedule = ::scheduleWifiAutoEvaluation,
                )
            }
        } finally {
            request?.fill(0)
        }
    }

    private fun wifiUnwrapDiscoveryResponse(query: WifiDiscoveryQuery): ByteArray? {
        if (query.purpose != PhoneStreamSession.Purpose.UNWRAP) return null
        return try {
            PairingStateStore.open(activity, query.desktopId, query.identityId).use { store ->
                val record = store.pairingRecord()
                if (!MessageDigest.isEqual(record.desktopId, query.desktopId) ||
                    !MessageDigest.isEqual(record.identityId, query.identityId)
                ) {
                    null
                } else {
                    productionIdentity.createWifiDiscoveryResponse(query)
                }
            }
        } catch (_: Exception) {
            null
        }
    }

    private fun preparePhoneUnwrap(
        message: ByteArray,
        transport: RequestTransport,
        session: PhoneStreamSession? = null,
    ): PendingPhoneUnwrap {
        check((transport == RequestTransport.QR) == (session == null))
        val scope = OfflineEnvelopeCrypto.requestScope(message)
        var store: PairingStateStore? = null
        try {
            store = PairingStateStore.open(activity, scope.desktopId, scope.identityId)
            val started = SystemClock.elapsedRealtime()
            val now = System.currentTimeMillis()
            val verified = OfflineEnvelopeCrypto.verifyRequestAndConsume(
                message,
                store,
                now / 1_000,
            )
            val parsed = TaggedRecipientCrypto.parse(verified.request.stanza)
            val prepared = productionIdentity.prepareIdentityAgreement(
                verified.request.identityId,
                parsed.ephemeralPublic,
            )
            TaggedRecipientCrypto.requireMatchingTag(prepared.identityPublicKey, verified.request.stanza)
            return PendingPhoneUnwrap(
                transport = transport,
                streamSession = session,
                token = UUID.randomUUID(),
                cancellation = CancellationSignal(),
                agreement = prepared.agreement,
                ephemeralPublicKey = parsed.ephemeralPublic,
                identityPublicKey = prepared.identityPublicKey,
                stanza = verified.request.stanza,
                request = verified,
                signedDeadline = SignedRequestDeadline(verified.request.expiresAtUnix, now, started),
                requestFingerprint = verified.digest.toHex(),
                callerHint = verified.request.callerHint?.let(::displayHint),
                desktopLabel = displayHint(store.pairingRecord().desktopLabel),
            )
        } finally {
            store?.close()
            scope.desktopId.fill(0)
            scope.identityId.fill(0)
        }
    }

    private fun showPhoneUnwrapPrompt(pending: PendingPhoneUnwrap, invoke: Invoke?) {
        if (!isPhoneUnwrapActive(pending.token)) return
        try {
            val cryptoObject = BiometricPrompt.CryptoObject::class.java
                .getConstructor(KeyAgreement::class.java)
                .newInstance(pending.agreement)
            val language = activity.presentationLanguage()
            val hint = pending.callerHint.orEmpty().ifBlank { language.text("No caller hint", "未提供应用名称") }
            val desktop = pending.desktopLabel.ifBlank { language.text("Unnamed desktop", "未命名电脑") }
            val prompt = BiometricPrompt.Builder(activity)
                .setTitle(language.text("Approve one file-key unwrap", "验证本次文件密钥解封"))
                .setSubtitle(language.text("Untrusted caller hint: $hint", "应用名称（未经验证）：$hint"))
                .setDescription(
                    language.text("Request ", "请求指纹：") + pending.requestFingerprint + "\n" +
                        language.text("Untrusted desktop label: ", "电脑名称（未经验证）：") + desktop,
                )
                .setAllowedAuthenticators(BiometricManagerCompat.STRONG)
                .setNegativeButton(language.text("Cancel", "取消"), activity.mainExecutor) { _, _ ->
                    finishPhoneUnwrap(pending.token, invoke, "user_cancelled", true)
                }
                .build()
            val deadline = UnwrapDeadline(
                pending.signedDeadline, System.currentTimeMillis(), SystemClock.elapsedRealtime(),
                AUTHENTICATION_TIMEOUT_MILLIS, "authentication_timeout",
            )
            if (deadline.timeoutMillis == 0L) {
                finishPhoneUnwrap(pending.token, invoke, "request_expired", true)
                return
            }
            pending.timeout = Runnable {
                finishPhoneUnwrap(pending.token, invoke, deadline.timeoutReason, true)
            }
            check(mainHandler.postDelayed(pending.timeout!!, deadline.timeoutMillis))
            synchronized(stateLock) {
                if (!unwrapOperations.isActive(pending.token)) return
                pending.deadlineUnixMs = deadline.deadlineUnixMs
                notifyRuntimeChanged()
            }
            prompt.authenticate(
                cryptoObject,
                pending.cancellation,
                activity.mainExecutor,
                phoneUnwrapAuthenticationCallback(pending, invoke, deadline),
            )
        } catch (_: Exception) {
            finishPhoneUnwrap(pending.token, invoke, "unsupported_api", true)
        }
    }

    private fun phoneUnwrapAuthenticationCallback(
        pending: PendingPhoneUnwrap,
        invoke: Invoke?,
        deadline: UnwrapDeadline,
    ) = object : BiometricPrompt.AuthenticationCallback() {
        override fun onAuthenticationSucceeded(result: BiometricPrompt.AuthenticationResult) {
            if (!isPhoneUnwrapActive(pending.token)) return
            val returned = try {
                result.cryptoObject?.javaClass?.getMethod("getKeyAgreement")
                    ?.invoke(result.cryptoObject) as? KeyAgreement
            } catch (_: ReflectiveOperationException) {
                null
            }
            if (returned !== pending.agreement) {
                finishPhoneUnwrap(pending.token, invoke, "agreement_failed", true)
                return
            }
            performPhoneUnwrap(pending, returned, invoke, deadline)
        }

        override fun onAuthenticationFailed() {
            when (authenticationFailureDisposition()) {
                AuthenticationFailureDisposition.KEEP_PENDING -> Unit
                AuthenticationFailureDisposition.TERMINATE ->
                    finishPhoneUnwrap(pending.token, invoke, "authentication_failed", true)
            }
        }

        override fun onAuthenticationError(errorCode: Int, errString: CharSequence) {
            finishPhoneUnwrap(
                pending.token,
                invoke,
                deadline.failureReason(
                    authenticationErrorCategory(errorCode), System.currentTimeMillis(), SystemClock.elapsedRealtime(),
                ),
                false,
            )
        }
    }

    private fun performPhoneUnwrap(
        pending: PendingPhoneUnwrap,
        agreement: KeyAgreement,
        invoke: Invoke?,
        deadline: UnwrapDeadline,
    ) {
        var secret: ByteArray? = null
        var fileKey: ByteArray? = null
        var response: ByteArray? = null
        try {
            if (!isPhoneUnwrapActive(pending.token)) return
            deadline.elapsedReason(System.currentTimeMillis(), SystemClock.elapsedRealtime())?.let { reason ->
                finishPhoneUnwrap(pending.token, invoke, reason, false)
                return
            }
            agreement.doPhase(pending.ephemeralPublicKey, true)
            secret = agreement.generateSecret()
            fileKey = TaggedRecipientCrypto.unwrapWithSharedSecret(
                pending.identityPublicKey,
                pending.stanza,
                secret,
            )
            response = productionIdentity.createUnwrapResponse(pending.request, fileKey)
            val streamSession = pending.streamSession
            if (streamSession != null) {
                startStreamResponse(pending, streamSession, response)
                response = null // Only the writer may clear the buffer after handoff.
                return
            }
            val qrInvoke = invoke ?: throw OfflineEnvelopeCrypto.ProtocolException()
            val prepared = PreparedUnwrapResponse(
                pending.requestFingerprint,
                QrFraming.fragment(response, RESPONSE_QR_CHUNK_BYTES),
            )
            showUnwrapResponse(pending, prepared, qrInvoke)
        } catch (_: KeyPermanentlyInvalidatedException) {
            finishPhoneUnwrap(pending.token, invoke, "key_permanently_invalidated", false)
        } catch (_: Exception) {
            finishPhoneUnwrap(pending.token, invoke, "agreement_failed", false)
        } finally {
            secret?.fill(0)
            fileKey?.fill(0)
            response?.fill(0)
        }
    }

    private fun showUnwrapResponse(pending: PendingPhoneUnwrap, prepared: PreparedUnwrapResponse, invoke: Invoke) {
        // The native dialog keeps the QR frames. Only its public display model reaches runtimeStatus.
        val now = System.currentTimeMillis()
        val left = pending.signedDeadline.remaining(now, SystemClock.elapsedRealtime())
        if (left == 0L) {
            finishPhoneUnwrap(pending.token, invoke, "request_expired", false)
            return
        }
        val display = pending.presentation("displaying_response", now + left)
        lateinit var controller: NativeUnwrapResponseController
        fun finish(error: String?) {
            synchronized(stateLock) {
                if (activeUnwrapResponse !== controller) return
                activeUnwrapResponse = null
                feedback.finish(RequestTransport.QR, error)
            }
            invoke.resolve(phoneUnwrapReport(true, error == null, prepared.requestFingerprint, error))
        }
        controller = NativeUnwrapResponseController(
            activity, prepared, display, pending.signedDeadline, onComplete = { finish(null) }, onFailure = ::finish,
        )
        synchronized(stateLock) {
            val owned = unwrapOperations.takePending(pending.token) ?: return
            owned.timeout?.let(mainHandler::removeCallbacks)
            activeUnwrapResponse = controller
            notifyRuntimeChanged()
            try {
                controller.start()
            } catch (_: Exception) {
                controller.failPresentation()
            }
        }
    }

    private fun finishPhoneUnwrap(token: UUID, invoke: Invoke?, error: String, cancel: Boolean) {
        val pending = synchronized(stateLock) {
            unwrapOperations.takePending(token)?.also { recordRequestResult(it, error) }
        } ?: return
        pending.timeout?.let(mainHandler::removeCallbacks)
        if (cancel && !pending.cancellation.isCanceled) pending.cancellation.cancel()
        pending.streamSession?.close()
        invoke?.resolve(phoneUnwrapReport(false, false, pending.requestFingerprint, error))
        if (pending.transport == RequestTransport.WIFI) {
            scheduleWifiAutoEvaluation(0)
        }
    }

    private fun recordRequestResult(owned: PendingPhoneUnwrap, error: String?) {
        feedback.finish(owned.transport, error)
        if (owned.transport == RequestTransport.WIFI) {
            wifiAutoState = if (wifiAutoEnabled) WIFI_STATE_SUSPENDED else WIFI_STATE_DISABLED
        }
    }

    private fun startStreamResponse(
        owned: PendingPhoneUnwrap,
        session: PhoneStreamSession,
        response: ByteArray,
    ) {
        val token = owned.token
        owned.timeout?.let(mainHandler::removeCallbacks)
        val deadline = UnwrapDeadline(
            owned.signedDeadline, System.currentTimeMillis(), SystemClock.elapsedRealtime(),
            PhoneStreamSession.WRITE_TIMEOUT_MS, "send_timeout",
        )
        val timeout = Runnable { finishStreamResponse(token, deadline.timeoutReason) }
        try {
            synchronized(stateLock) {
                if (unwrapOperations.beginResponse(token) == null) {
                    response.fill(0)
                    return
                }
                owned.timeout = timeout
                owned.deadlineUnixMs = deadline.deadlineUnixMs
                notifyRuntimeChanged()
            }
            if (deadline.timeoutMillis == 0L) {
                response.fill(0)
                finishStreamResponse(token, "request_expired")
                return
            }
            check(mainHandler.postDelayed(timeout, deadline.timeoutMillis))
            val failure = owned.streamFailureCategory ?: "agreement_failed"
            session.sendUnwrapResponse(response, canWrite = {
                deadline.elapsedReason(System.currentTimeMillis(), SystemClock.elapsedRealtime()) == null
            }) { sent ->
                val elapsed = deadline.elapsedReason(System.currentTimeMillis(), SystemClock.elapsedRealtime())
                val result = elapsed ?: if (sent) null else failure
                mainHandler.post { finishStreamResponse(token, result) }
            }
        } catch (_: Exception) {
            response.fill(0)
            finishStreamResponse(token, owned.streamFailureCategory ?: "agreement_failed")
        }
    }

    private fun finishStreamResponse(token: UUID, error: String?) {
        val completed = synchronized(stateLock) {
            unwrapOperations.takeResponse(token)?.also { recordRequestResult(it, error) }
        } ?: return
        completed.timeout?.let(mainHandler::removeCallbacks)
        completed.streamSession?.close()
        val sent = error == null
        completed.invoke?.resolve(phoneUnwrapReport(sent, sent, completed.requestFingerprint, error))
        if (completed.transport == RequestTransport.WIFI) scheduleWifiAutoEvaluation(0)
    }

    private fun isPhoneUnwrapActive(token: UUID): Boolean = synchronized(stateLock) {
        unwrapOperations.isActive(token)
    }

    private fun cancelPhoneUnwrap(error: String) {
        val pending = synchronized(stateLock) {
            unwrapOperations.cancelMatching { true }?.also { recordRequestResult(it, "left_foreground") }
        } ?: return
        pending.timeout?.let(mainHandler::removeCallbacks)
        pending.streamSession?.close()
        if (!pending.cancellation.isCanceled) pending.cancellation.cancel()
        pending.invoke?.resolve(phoneUnwrapReport(false, false, pending.requestFingerprint, error))
    }

    private fun cancelUnwrapResponse() {
        synchronized(stateLock) { activeUnwrapResponse }?.cancel()
    }

    private fun cancelUsbSession() {
        val session = synchronized(stateLock) {
            activeUsbToken = null
            activeUsbSession.also { activeUsbSession = null }
        }
        session?.close()
    }

    private fun stopWifiAutoOperation(
        error: String,
        includePendingAuthorization: Boolean,
    ): Boolean {
        var pending: PendingPhoneUnwrap? = null
        var listener: PhoneWifiListener? = null
        var discovery: WifiDiscoveryResponder? = null
        var session: PhoneStreamSession? = null
        var cancelled = false
        synchronized(stateLock) {
            replayBanner.clear()
            wifiEvaluationGeneration += 1
            streamPairing?.takeIf { it.wifi }?.cancel(error)
            val currentPending = if (includePendingAuthorization) {
                unwrapOperations.cancelMatching { it.transport == RequestTransport.WIFI }
            } else null
            if (currentPending != null) {
                recordRequestResult(currentPending, error)
                pending = currentPending
                cancelled = true
            } else if (
                activeWifiToken != null || activeWifiListener != null ||
                    activeWifiDiscovery != null || activeWifiSession != null
            ) {
                activeWifiToken = null
                listener = activeWifiListener
                activeWifiListener = null
                discovery = activeWifiDiscovery
                activeWifiDiscovery = null
                session = activeWifiSession
                activeWifiSession = null
                cancelled = true
            }
            wifiAutoState = if (wifiAutoEnabled) WIFI_STATE_SUSPENDED else WIFI_STATE_DISABLED
        }
        pending?.let { current ->
            current.timeout?.let(mainHandler::removeCallbacks)
            current.streamSession?.close()
            if (!current.cancellation.isCanceled) current.cancellation.cancel()
            current.invoke?.resolve(
                phoneUnwrapReport(false, false, current.requestFingerprint, error),
            )
        }
        listener?.close()
        discovery?.close()
        session?.close()
        return cancelled
    }

    private fun wifiOperationActive(): Boolean =
        activeWifiToken != null || activeWifiListener != null || activeWifiDiscovery != null ||
            activeWifiSession != null ||
            activePhoneUnwrap?.transport == RequestTransport.WIFI ||
            activeStreamResponse?.transport == RequestTransport.WIFI

    private fun wifiForegroundChanged(foreground: Boolean) {
        synchronized(stateLock) {
            wifiForeground = foreground
            wifiEvaluationGeneration += 1
            wifiAutoState = if (wifiAutoEnabled) WIFI_STATE_SUSPENDED else WIFI_STATE_DISABLED
        }
        if (foreground) {
            wifiNetworkMonitor.start()
            scheduleWifiAutoEvaluation(0)
        } else {
            // MainActivity delivers this event directly. Do not rely on Tauri's process
            // lifecycle observer being registered: every foreground operation, including
            // a USB or Wi-Fi transcript awaiting confirmation, must terminate here.
            onStop()
        }
    }

    private fun wifiNetworkChanged(ready: Boolean) {
        val active = synchronized(stateLock) {
            if (wifiNetworkReady != ready) notifyRuntimeChanged()
            wifiNetworkReady = ready
            wifiRetry.reset()
            (wifiAutoEnabled || streamPairing?.wifi == true) && wifiForeground
        }
        if (!active) return
        // Never carry a listener, multicast reception lock or pending authorization
        // across a network generation. Consumed requests remain consumed.
        stopWifiAutoOperation(WIFI_TRANSPORT_FAILURE, includePendingAuthorization = true)
        scheduleWifiAutoEvaluation(0)
    }

    private fun scheduleWifiAutoEvaluation(delayMillis: Long) {
        val generation = synchronized(stateLock) {
            if (!wifiAutoEnabled || !wifiForeground) return
            if (!wifiOperationActive() && wifiAutoState != WIFI_STATE_WAITING_FOR_PREREQUISITES) {
                wifiAutoState = WIFI_STATE_SUSPENDED
            }
            wifiEvaluationGeneration += 1
            wifiEvaluationGeneration
        }
        mainHandler.postDelayed({ evaluateWifiAutoListen(generation) }, delayMillis)
    }

    private fun evaluateWifiAutoListen(generation: Long) {
        val shouldCheckPrerequisites = synchronized(stateLock) {
            if (generation != wifiEvaluationGeneration || !wifiAutoEnabled || !wifiForeground) {
                return
            }
            if (wifiOperationActive()) return
            if (nonWifiOperationActive()) {
                wifiAutoState = WIFI_STATE_SUSPENDED
                false
            } else {
                true
            }
        }
        if (!shouldCheckPrerequisites) {
            scheduleWifiAutoEvaluation(WIFI_SUSPENDED_RECHECK_MILLIS)
            return
        }
        val ready = wifiPrerequisitesReady()
        val token = synchronized(stateLock) {
            if (generation != wifiEvaluationGeneration || !wifiAutoEnabled || !wifiForeground ||
                wifiOperationActive() || nonWifiOperationActive()
            ) {
                return
            }
            if (!ready) {
                wifiAutoState = WIFI_STATE_WAITING_FOR_PREREQUISITES
                wifiAutoError = null
                null
            } else {
                UUID.randomUUID().also {
                    activeWifiToken = it
                    wifiAutoState = WIFI_STATE_SUSPENDED
                    wifiAutoError = null
                }
            }
        }
        if (token == null) {
            scheduleWifiAutoEvaluation(WIFI_SUSPENDED_RECHECK_MILLIS)
        } else {
            Thread({ runWifiAutoUnwrap(token) }, "phone-wifi-auto-listen").start()
        }
    }

    private fun wifiPrerequisitesReady(): Boolean = try {
        synchronized(stateLock) { wifiNetworkReady } &&
            hasUsableWifiPairing(PairingStateStore.list(activity, productionIdentity.open().public.identityId))
    } catch (_: Exception) {
        false
    }

    private fun preemptPassiveWifiForLocalOperation(): Boolean {
        var listener: PhoneWifiListener? = null
        var discovery: WifiDiscoveryResponder? = null
        synchronized(stateLock) {
            replayBanner.clear()
            if (streamPairing != null || activeWifiSession != null ||
                activePhoneUnwrap?.transport == RequestTransport.WIFI ||
                activeStreamResponse?.transport == RequestTransport.WIFI
            ) {
                return false
            }
            if (activeWifiToken != null || activeWifiListener != null || activeWifiDiscovery != null) {
                activeWifiToken = null
                listener = activeWifiListener
                activeWifiListener = null
                discovery = activeWifiDiscovery
                activeWifiDiscovery = null
                wifiEvaluationGeneration += 1
            }
            if (wifiAutoEnabled) wifiAutoState = WIFI_STATE_SUSPENDED
            wifiAutoError = null
        }
        listener?.close()
        discovery?.close()
        scheduleWifiAutoEvaluation(WIFI_SUSPENDED_RECHECK_MILLIS)
        return true
    }

    private fun wifiAutoListenStatusReport(error: String? = null): JSObject =
        synchronized(stateLock) {
            JSObject().apply {
                put("enabled", wifiAutoEnabled)
                put("networkReady", wifiNetworkReady)
                val state = if (wifiAutoState == WIFI_STATE_LISTENING &&
                    (!wifiAutoEnabled || !wifiForeground || !wifiNetworkReady ||
                        !wifiEndpointsReady(activeWifiListener, activeWifiDiscovery))
                ) {
                    WIFI_STATE_SUSPENDED
                } else {
                    wifiAutoState
                }
                put("state", state)
                put("errorCategory", error ?: wifiAutoError)
            }
        }

    private fun verifyPairingOfferForScan(message: ByteArray): PairingOfferScanDisplay {
        val verified = OfflineEnvelopeCrypto.verifyPairingOffer(message)
        return try {
            PairingOfferScanDisplay(
                desktopLabel = verified.offer.desktopLabel,
                offerFingerprint = verified.digest.toHex(),
            )
        } finally {
            verified.encoded.fill(0)
            verified.digest.fill(0)
            verified.offer.desktopId.fill(0)
            verified.offer.nonce.fill(0)
        }
    }

    private fun ByteArray.toHex(): String = joinToString(separator = "") { byte ->
        "%02x".format(byte.toInt() and 0xff)
    }

    internal fun beginNativePairingConfirmation(
        signedOffer: ByteArray,
        signedResponse: ByteArray,
    ): PairingConfirmationDisplay = pairingConfirmation.begin(signedOffer, signedResponse)

    internal fun confirmNativePairing(
        displayedFingerprint: String,
        nowUnix: Long,
    ): CommittedPairingDisplay = pairingConfirmation.confirm(displayedFingerprint, nowUnix)

    internal fun cancelPendingPairing() {
        pairingConfirmation.cancel()
    }

    private fun prepareAgreement(invoke: Invoke): PendingAgreement? {
        if (!keys.hasTrackedProbe()) {
            invoke.resolve(agreementReport(false, false, "key_not_found"))
            return null
        }
        if (!keys.isUsableStrongBoxProbe()) {
            invoke.resolve(agreementReport(false, false, "wrong_security_level"))
            return null
        }

        val privateKey = keys.privateKey()
        val probePublicKey = keys.publicKey()
        if (privateKey == null || probePublicKey == null) {
            invoke.resolve(agreementReport(false, false, "key_not_found"))
            return null
        }

        val peerGenerator = KeyPairGenerator.getInstance("EC")
        peerGenerator.initialize(ECGenParameterSpec("secp256r1"))
        val ephemeralKeyPair = peerGenerator.generateKeyPair()
        if (!isP256PublicKey(ephemeralKeyPair.public)) {
            invoke.resolve(agreementReport(false, false, "invalid_peer_key"))
            return null
        }

        val expectedFileKey = ByteArray(TaggedRecipientCrypto.FILE_KEY_BYTES)
        SecureRandom().nextBytes(expectedFileKey)
        val identityId = ByteArray(TaggedRecipientCrypto.FILE_KEY_BYTES)
        SecureRandom().nextBytes(identityId)
        val desktopSelectionKeyPair = KeyPairGenerator.getInstance("EC").apply {
            initialize(ECGenParameterSpec("secp256r1"))
        }.generateKeyPair()
        val stanza = try {
            TaggedRecipientCrypto.wrapV2ForTest(
                phoneIdentityPublic = probePublicKey,
                desktopSelectionPublic = desktopSelectionKeyPair.public,
                ephemeralPrivate = ephemeralKeyPair.private,
                ephemeralPublic = ephemeralKeyPair.public,
                identityId = identityId,
                fileKey = expectedFileKey,
            )
        } catch (_: Exception) {
            expectedFileKey.fill(0)
            invoke.resolve(agreementReport(false, false, "agreement_failed"))
            return null
        } finally {
            identityId.fill(0)
        }
        val protocolGenerator = KeyPairGenerator.getInstance("EC").apply {
            initialize(ECGenParameterSpec("secp256r1"))
        }
        val desktopSigning = protocolGenerator.generateKeyPair()
        val desktopSession = protocolGenerator.generateKeyPair()
        val phoneSigning = protocolGenerator.generateKeyPair()
        val verifiedRequest = try {
            OfflineEnvelopeCrypto.createSignedRequest(
                stanza,
                desktopSigning,
                desktopSession.public,
                System.currentTimeMillis() / 1000,
                SecureRandom(),
            )
        } catch (_: Exception) {
            expectedFileKey.fill(0)
            invoke.resolve(agreementReport(false, false, "agreement_failed"))
            return null
        }

        val agreement = KeyAgreement.getInstance("ECDH", "AndroidKeyStore")
        agreement.init(privateKey)
        val pending = PendingAgreement(
            token = UUID.randomUUID(),
            invoke = invoke,
            cancellation = CancellationSignal(),
            agreement = agreement,
            ephemeralPublicKey = ephemeralKeyPair.public,
            probePublicKey = probePublicKey,
            stanza = stanza,
            expectedFileKey = expectedFileKey,
            verifiedRequest = verifiedRequest,
            phoneSigning = phoneSigning,
            desktopSession = desktopSession,
        )

        synchronized(stateLock) {
            if (nativeOperationActive()) {
                expectedFileKey.fill(0)
                invoke.resolve(agreementReport(false, false, "authentication_failed"))
                return null
            }
            active = pending
        }
        return pending
    }

    private fun showPrompt(pending: PendingAgreement) {
        if (!isActive(pending.token)) return
        try {
            val cryptoObject = BiometricPrompt.CryptoObject::class.java
                .getConstructor(KeyAgreement::class.java)
                .newInstance(pending.agreement)
            val language = activity.presentationLanguage()
            val prompt = BiometricPrompt.Builder(activity)
                .setTitle(language.text("Approve tagged-recipient probe", "验证标签收件人测试"))
                .setSubtitle(language.text("Authorizes this disposable StrongBox unwrap only", "仅授权本次 StrongBox 测试解封"))
                .setAllowedAuthenticators(BiometricManagerCompat.STRONG)
                .setNegativeButton(language.text("Cancel", "取消"), activity.mainExecutor) { _, _ ->
                    complete(pending.token, false, false, "user_cancelled", true)
                }
                .build()

            pending.timeout = Runnable {
                complete(pending.token, false, false, "authentication_timeout", true)
            }
            mainHandler.postDelayed(pending.timeout!!, AUTHENTICATION_TIMEOUT_MILLIS)
            prompt.authenticate(
                cryptoObject,
                pending.cancellation,
                activity.mainExecutor,
                authenticationCallback(pending),
            )
        } catch (_: Exception) {
            complete(pending.token, false, false, "unsupported_api", true)
        }
    }

    private fun authenticationCallback(pending: PendingAgreement) =
        object : BiometricPrompt.AuthenticationCallback() {
            override fun onAuthenticationSucceeded(result: BiometricPrompt.AuthenticationResult) {
                if (!isActive(pending.token)) return
                val returnedAgreement = try {
                    result.cryptoObject?.javaClass?.getMethod("getKeyAgreement")
                        ?.invoke(result.cryptoObject) as? KeyAgreement
                } catch (_: ReflectiveOperationException) {
                    null
                }
                if (returnedAgreement !== pending.agreement) {
                    complete(pending.token, false, false, "agreement_failed", true)
                    return
                }
                performAgreement(pending, returnedAgreement)
            }

            override fun onAuthenticationFailed() {
                when (authenticationFailureDisposition()) {
                    AuthenticationFailureDisposition.KEEP_PENDING -> Unit
                    AuthenticationFailureDisposition.TERMINATE ->
                        complete(pending.token, false, false, "authentication_failed", true)
                }
            }

            override fun onAuthenticationError(errorCode: Int, errString: CharSequence) {
                val category = authenticationErrorCategory(errorCode)
                complete(pending.token, false, false, category, false)
            }
        }

    private fun performAgreement(pending: PendingAgreement, agreement: KeyAgreement) {
        var phoneSecret: ByteArray? = null
        var unwrappedFileKey: ByteArray? = null
        try {
            agreement.doPhase(pending.ephemeralPublicKey, true)
            phoneSecret = agreement.generateSecret()
            unwrappedFileKey = TaggedRecipientCrypto.unwrapWithSharedSecret(
                pending.probePublicKey,
                pending.stanza,
                phoneSecret,
            )
            val matches = MessageDigest.isEqual(unwrappedFileKey, pending.expectedFileKey)
            if (!matches) {
                complete(pending.token, true, false, "agreement_mismatch", false)
                return
            }
            val response = OfflineEnvelopeCrypto.sealResponse(
                pending.verifiedRequest,
                unwrappedFileKey,
                pending.phoneSigning,
                SecureRandom(),
            )
            val returnedFileKey = OfflineEnvelopeCrypto.openResponse(
                response.encoded,
                pending.verifiedRequest,
                pending.phoneSigning.public,
                pending.desktopSession.private,
            )
            val envelopeMatches = MessageDigest.isEqual(returnedFileKey, pending.expectedFileKey)
            returnedFileKey.fill(0)
            complete(
                pending.token,
                true,
                envelopeMatches,
                if (envelopeMatches) null else "agreement_mismatch",
                false,
            )
        } catch (_: KeyPermanentlyInvalidatedException) {
            complete(pending.token, true, false, "key_permanently_invalidated", false)
        } catch (_: Exception) {
            complete(pending.token, true, false, "agreement_failed", false)
        } finally {
            phoneSecret?.fill(0)
            unwrappedFileKey?.fill(0)
        }
    }

    private fun complete(
        token: UUID,
        authenticated: Boolean,
        matches: Boolean,
        error: String?,
        cancel: Boolean,
    ) {
        val pending = synchronized(stateLock) {
            val current = active
            if (current?.token != token) null else current.also { active = null }
        } ?: return
        pending.timeout?.let(mainHandler::removeCallbacks)
        if (cancel && !pending.cancellation.isCanceled) pending.cancellation.cancel()
        pending.expectedFileKey.fill(0)
        pending.invoke.resolve(agreementReport(authenticated, matches, error))
    }

    private fun cancelActive(error: String) {
        val token = synchronized(stateLock) { active?.token } ?: return
        complete(token, false, false, error, true)
    }

    private fun isActive(token: UUID): Boolean = synchronized(stateLock) { active?.token == token }

    private fun nativeOperationActive(): Boolean =
        active != null || activeQrScanner != null || activePairingResponse != null || streamPairing != null ||
            activePhoneUnwrap != null || activeStreamResponse != null ||
            activeUnwrapResponse != null ||
            activeUsbSession != null || activeUsbToken != null ||
            activeWifiListener != null || activeWifiDiscovery != null ||
            activeWifiSession != null || activeWifiToken != null ||
            cameraPermissionPending ||
            pairingPermissionPending || unwrapPermissionPending || activeLifecycle != null ||
            activeProvisioning

    private fun nonWifiOperationActive(): Boolean =
        active != null || activeQrScanner != null || activePairingResponse != null || streamPairing != null ||
            (activePhoneUnwrap != null &&
                activePhoneUnwrap?.transport != RequestTransport.WIFI) ||
            (activeStreamResponse != null &&
                activeStreamResponse?.transport != RequestTransport.WIFI) ||
            activeUnwrapResponse != null || activeUsbSession != null || activeUsbToken != null ||
            cameraPermissionPending || pairingPermissionPending || unwrapPermissionPending ||
            activeLifecycle != null || activeProvisioning

    private fun startLifecycleConfirmation(
        invoke: Invoke,
        title: String,
        message: String,
        positiveLabel: String,
        state: String = "ready",
        operation: () -> JSObject,
    ) {
        if (!preemptPassiveWifiForLocalOperation()) {
            invoke.resolve(lifecycleReport(false, state, "operation_active"))
            return
        }
        synchronized(stateLock) {
            if (nativeOperationActive()) {
                invoke.resolve(lifecycleReport(false, state, "operation_active"))
                return
            }
            activeLifecycle = PendingLifecycle(invoke, state)
        }
        activity.runOnUiThread {
            // onStop can have cancelled this invocation while it waited for the UI thread.
            if (!synchronized(stateLock) { activeLifecycle?.invoke === invoke && wifiForeground }) {
                finishLifecycle(invoke, lifecycleReport(false, state, "lifecycle_cancelled"))
                return@runOnUiThread
            }
            val language = activity.presentationLanguage()
            val dialog = AlertDialog.Builder(activity)
                .setTitle(title)
                .setMessage(message)
                .setNegativeButton(language.text("Cancel", "取消")) { _, _ ->
                    finishLifecycle(invoke, lifecycleReport(false, state, "user_cancelled"))
                }
                .setPositiveButton(positiveLabel, null)
                .create()
            // Back and outside taps dismiss an AlertDialog without pressing Cancel.
            dialog.setOnDismissListener {
                finishLifecycle(invoke, lifecycleReport(false, state, "user_cancelled"))
            }
            dialog.setOnShowListener {
                dialog.getButton(AlertDialog.BUTTON_POSITIVE).setOnClickListener {
                    if (!synchronized(stateLock) { activeLifecycle?.dialog === dialog && wifiForeground }) {
                        return@setOnClickListener
                    }
                    val result = try {
                        operation()
                    } catch (error: PairingStateStore.PairingStateException) {
                        lifecycleReport(false, "unavailable", pairingCategory(error.category))
                    } catch (error: PhoneIdentityKeyStore.KeyStoreException) {
                        lifecycleReport(false, "unavailable", keyStoreCategory(error.category))
                    } catch (_: Exception) {
                        lifecycleReport(false, "unavailable", "storage_failed")
                    }
                    finishLifecycle(invoke, result)
                    dialog.dismiss()
                }
            }
            synchronized(stateLock) {
                activeLifecycle?.takeIf { it.invoke === invoke }?.dialog = dialog
            }
            dialog.show()
        }
    }

    private fun finishLifecycle(invoke: Invoke, report: JSObject) {
        val pending = synchronized(stateLock) {
            activeLifecycle?.takeIf { it.invoke === invoke }?.also { activeLifecycle = null }
        } ?: return
        pending.dialog?.setOnDismissListener(null)
        invoke.resolve(report)
        scheduleWifiAutoEvaluation(0)
    }

    private fun cancelLifecycle() {
        val pending = synchronized(stateLock) {
            activeLifecycle.also { activeLifecycle = null }
        } ?: return
        pending.dialog?.dismiss()
        pending.invoke.resolve(lifecycleReport(false, pending.state, "lifecycle_cancelled"))
    }

    private fun identityStatusReport(forcedError: String? = null): JSObject {
        if (forcedError != null) {
            return JSObject().apply {
                put("state", "unavailable")
                put("publicRecipient", null)
                put("pairedDesktops", JSONArray())
                put("recoveryRequired", true)
                put("errorCategory", forcedError)
            }
        }
        return try {
            val provision = productionIdentity.open()
            val pairings = PairingStateStore.list(activity, provision.public.identityId)
            JSObject().apply {
                put("state", "ready")
                put("publicRecipient", provision.public.recipient)
                put("pairedDesktops", JSONArray().apply {
                    pairings.forEach { pairing ->
                        put(JSObject().apply {
                            put("handle", pairing.handle)
                            put("displayLabel", displayHint(pairing.desktopLabel))
                            put("transcriptFingerprint", pairing.transcriptFingerprint)
                            put("deletionPending", pairing.deletionPending)
                        })
                    }
                })
                put("recoveryRequired", true)
                put("errorCategory", null)
            }
        } catch (error: PhoneIdentityKeyStore.KeyStoreException) {
            val state = when (error.category) {
                PhoneIdentityKeyStore.Category.MISSING -> "not_configured"
                PhoneIdentityKeyStore.Category.DELETION_PENDING -> "deletion_pending"
                else -> "unavailable"
            }
            JSObject().apply {
                put("state", state)
                put("publicRecipient", null)
                put("pairedDesktops", JSONArray())
                put("recoveryRequired", true)
                put("errorCategory", if (state == "not_configured") null else keyStoreCategory(error.category))
            }
        } catch (error: PairingStateStore.PairingStateException) {
            JSObject().apply {
                put("state", "unavailable")
                put("publicRecipient", null)
                put("pairedDesktops", JSONArray())
                put("recoveryRequired", true)
                put("errorCategory", pairingCategory(error.category))
            }
        }
    }

    private fun keyStoreCategory(category: PhoneIdentityKeyStore.Category): String = when (category) {
        PhoneIdentityKeyStore.Category.MISSING -> "identity_missing"
        PhoneIdentityKeyStore.Category.DELETION_PENDING -> "deletion_pending"
        PhoneIdentityKeyStore.Category.STRONGBOX_UNAVAILABLE -> "strongbox_unavailable"
        PhoneIdentityKeyStore.Category.UNSUPPORTED_API -> "unsupported_api"
        PhoneIdentityKeyStore.Category.ALREADY_EXISTS -> "identity_exists"
        else -> "identity_unavailable"
    }

    private fun pairingCategory(category: PairingStateStore.Category): String = when (category) {
        PairingStateStore.Category.MISSING -> "pairing_missing"
        PairingStateStore.Category.DELETION_PENDING -> "deletion_pending"
        PairingStateStore.Category.LOCKED -> "pairing_busy"
        else -> "pairing_state_failed"
    }

    private fun lifecycleReport(completed: Boolean, state: String, error: String?): JSObject =
        JSObject().apply {
            put("completed", completed)
            put("state", state)
            put("errorCategory", error)
        }

    private fun runPairingStorageDoctor(): JSObject {
        var store: PairingStateStore? = null
        var syntheticFileKey: ByteArray? = null
        var assembledOffer: ByteArray? = null
        var assembledResponse: ByteArray? = null
        var noBackupStorage = PairingStateStore.doctorRootIsNoBackup(activity)
        var qrFragmented = false
        var qrOutOfOrderReassembled = false
        var qrCorruptionRejected = false
        var qrTimeoutRejected = false
        var transcriptVerified = false
        var fingerprintMismatchRejected = false
        var cancellationRejected = false
        var confirmationCommitted = false
        var duplicateConfirmationRejected = false
        var atomicStateCreated = false
        var verifiedBeforeConsume = false
        var replayRejectedAfterReopen = false
        var wrongScopeRejected = false
        var missingStateRejectedAfterDelete = false
        var cleanupComplete: Boolean
        var errorCategory: String? = null
        try {
            if (!PairingStateStore.cleanupDoctorArtifacts(activity)) {
                throw PairingStateStore.PairingStateException(PairingStateStore.Category.STORAGE)
            }
            val generator = KeyPairGenerator.getInstance("EC").apply {
                initialize(ECGenParameterSpec("secp256r1"))
            }
            val identity = generator.generateKeyPair()
            val ephemeral = generator.generateKeyPair()
            val desktopSigning = generator.generateKeyPair()
            val desktopSelection = generator.generateKeyPair()
            val desktopSession = generator.generateKeyPair()
            val phoneSigning = generator.generateKeyPair()
            val random = SecureRandom()
            val transcript = OfflineEnvelopeCrypto.createSyntheticPairingTranscript(
                identity.public,
                desktopSigning,
                desktopSelection.public,
                phoneSigning,
                random,
            )
            val offerFrames = QrFraming.fragment(transcript.signedOffer, 64, random)
            val responseFrames = QrFraming.fragment(transcript.signedResponse, 64, random)
            qrFragmented = offerFrames.size > 1 && responseFrames.size > 1
            val reconstructedOffer = reassembleDoctorFrames(offerFrames)
            val reconstructedResponse = reassembleDoctorFrames(responseFrames)
            assembledOffer = reconstructedOffer
            assembledResponse = reconstructedResponse
            qrOutOfOrderReassembled = MessageDigest.isEqual(reconstructedOffer, transcript.signedOffer) &&
                MessageDigest.isEqual(reconstructedResponse, transcript.signedResponse)
            qrCorruptionRejected = rejectsDoctorQrConflict(offerFrames.first())
            qrTimeoutRejected = rejectsDoctorQrTimeout(offerFrames)
            val creator = PairingStateCreator { record, nowUnix ->
                PairingStateStore.createDoctor(activity, record, nowUnix)
            }
            val mismatch = PairingConfirmationSession.beginWithCreator(
                reconstructedOffer,
                reconstructedResponse,
                creator,
            )
            transcriptVerified = mismatch.display.desktopLabel == "Pairing confirmation Doctor" &&
                mismatch.display.transcriptFingerprint.length == 64
            val wrongFingerprint = mismatch.display.transcriptFingerprint.let { value ->
                (if (value[0] == '0') '1' else '0') + value.drop(1)
            }
            fingerprintMismatchRejected = try {
                mismatch.confirm(wrongFingerprint, System.currentTimeMillis() / 1000)
                false
            } catch (error: PairingConfirmationSession.PairingConfirmationException) {
                error.category == PairingConfirmationSession.Category.FINGERPRINT_MISMATCH
            }
            val cancelled = PairingConfirmationSession.beginWithCreator(
                reconstructedOffer,
                reconstructedResponse,
                creator,
            )
            cancelled.cancel()
            cancellationRejected = try {
                cancelled.confirm(cancelled.display.transcriptFingerprint, System.currentTimeMillis() / 1000)
                false
            } catch (error: PairingConfirmationSession.PairingConfirmationException) {
                error.category == PairingConfirmationSession.Category.SESSION_CLOSED
            }
            val confirmation = PairingConfirmationSession.beginWithCreator(
                reconstructedOffer,
                reconstructedResponse,
                creator,
            )
            val nowUnix = System.currentTimeMillis() / 1000
            val committed = confirmation.confirm(confirmation.display.transcriptFingerprint, nowUnix)
            confirmationCommitted = committed == confirmation.display.let {
                CommittedPairingDisplay(it.desktopLabel, it.transcriptFingerprint)
            }
            duplicateConfirmationRejected = try {
                confirmation.confirm(confirmation.display.transcriptFingerprint, nowUnix)
                false
            } catch (error: PairingConfirmationSession.PairingConfirmationException) {
                error.category == PairingConfirmationSession.Category.SESSION_CLOSED
            }
            val verifiedOffer = OfflineEnvelopeCrypto.verifyPairingOffer(transcript.signedOffer)
            val verifiedResponse = OfflineEnvelopeCrypto.verifyPairingResponse(
                transcript.signedResponse,
                verifiedOffer,
            )
            val record = StoredPairingRecord.fromVerifiedTranscript(verifiedOffer, verifiedResponse)
            syntheticFileKey = ByteArray(TaggedRecipientCrypto.FILE_KEY_BYTES).also {
                random.nextBytes(it)
            }
            val stanza = TaggedRecipientCrypto.wrapForTest(
                identity.public,
                ephemeral.private,
                ephemeral.public,
                syntheticFileKey,
            )
            val request = OfflineEnvelopeCrypto.createSignedRequestForPairing(
                stanza,
                desktopSigning,
                desktopSession.public,
                record.desktopId,
                record.identityId,
                nowUnix,
                random,
            )
            store = PairingStateStore.openDoctor(activity, record.desktopId, record.identityId)
            val stored = store.pairingRecord()
            atomicStateCreated = MessageDigest.isEqual(stored.desktopId, record.desktopId) &&
                MessageDigest.isEqual(stored.identityId, record.identityId) &&
                MessageDigest.isEqual(stored.offerDigest, record.offerDigest)
            val consumed = OfflineEnvelopeCrypto.verifyRequestAndConsume(
                request.signedBytes,
                store,
                nowUnix,
            )
            verifiedBeforeConsume = MessageDigest.isEqual(consumed.digest, request.digest)
            store.close()

            wrongScopeRejected = try {
                PairingStateStore.openDoctor(
                    activity,
                    record.desktopId.copyOf().also { it[0] = (it[0].toInt() xor 1).toByte() },
                    record.identityId,
                ).close()
                false
            } catch (_: PairingStateStore.PairingStateException) {
                true
            }

            store = PairingStateStore.openDoctor(activity, record.desktopId, record.identityId)
            replayRejectedAfterReopen = try {
                OfflineEnvelopeCrypto.verifyRequestAndConsume(request.signedBytes, store, nowUnix)
                false
            } catch (error: PairingStateStore.PairingStateException) {
                error.category == PairingStateStore.Category.REPLAY
            }
            store.deleteState()
            store.close()
            store = null
            missingStateRejectedAfterDelete = try {
                PairingStateStore.openDoctor(activity, record.desktopId, record.identityId).close()
                false
            } catch (error: PairingStateStore.PairingStateException) {
                error.category == PairingStateStore.Category.MISSING
            }
        } catch (error: PairingStateStore.PairingStateException) {
            errorCategory = when (error.category) {
                PairingStateStore.Category.REPLAY -> "replay"
                PairingStateStore.Category.CLOCK_ROLLBACK -> "clock_rollback"
                PairingStateStore.Category.CAPACITY -> "replay_capacity"
                else -> "pairing_state_failed"
            }
        } catch (_: Exception) {
            errorCategory = "pairing_state_failed"
        } finally {
            try {
                store?.close()
            } catch (_: Exception) {
                errorCategory = "pairing_state_failed"
            }
            syntheticFileKey?.fill(0)
            assembledOffer?.fill(0)
            assembledResponse?.fill(0)
            cleanupComplete = PairingStateStore.cleanupDoctorArtifacts(activity)
            if (!cleanupComplete && errorCategory == null) errorCategory = "pairing_state_failed"
            noBackupStorage = noBackupStorage && PairingStateStore.doctorRootIsNoBackup(activity)
        }
        return JSObject().apply {
            put("noBackupStorage", noBackupStorage)
            put("qrFragmented", qrFragmented)
            put("qrOutOfOrderReassembled", qrOutOfOrderReassembled)
            put("qrCorruptionRejected", qrCorruptionRejected)
            put("qrTimeoutRejected", qrTimeoutRejected)
            put("transcriptVerified", transcriptVerified)
            put("fingerprintMismatchRejected", fingerprintMismatchRejected)
            put("cancellationRejected", cancellationRejected)
            put("confirmationCommitted", confirmationCommitted)
            put("duplicateConfirmationRejected", duplicateConfirmationRejected)
            put("atomicStateCreated", atomicStateCreated)
            put("verifiedBeforeConsume", verifiedBeforeConsume)
            put("replayRejectedAfterReopen", replayRejectedAfterReopen)
            put("wrongScopeRejected", wrongScopeRejected)
            put("missingStateRejectedAfterDelete", missingStateRejectedAfterDelete)
            put("cleanupComplete", cleanupComplete)
            put("errorCategory", errorCategory)
        }
    }

    private fun reassembleDoctorFrames(frames: List<EncodedQrFrame>): ByteArray {
        val reassembler = QrReassembler()
        var nowMs = 1_000L
        val order = frames.indices.reversed()
        val first = order.first()
        reassembler.push(frames[first].value, nowMs++)
        reassembler.push(frames[first].value, nowMs++)
        for (index in order.drop(1)) {
            when (val status = reassembler.push(frames[index].value, nowMs++)) {
                is QrAssemblyStatus.Complete -> return status.message
                is QrAssemblyStatus.InProgress -> Unit
            }
        }
        throw QrFraming.QrException(QrFraming.Category.MALFORMED_FRAME)
    }

    private fun rejectsDoctorQrConflict(frame: EncodedQrFrame): Boolean {
        val decoded = QrFraming.decode(frame.value)
        val changed = decoded.chunk.copyOf().also { it[0] = (it[0].toInt() xor 1).toByte() }
        val conflicting = try {
            QrFraming.encode(
                QrFraming.Frame(
                    decoded.transferId,
                    decoded.digest,
                    decoded.index,
                    decoded.count,
                    decoded.totalLength,
                    changed,
                ),
            )
        } finally {
            decoded.chunk.fill(0)
            changed.fill(0)
        }
        val reassembler = QrReassembler()
        reassembler.push(frame.value, 0)
        return try {
            reassembler.push(conflicting.value, 1)
            false
        } catch (error: QrFraming.QrException) {
            error.category == QrFraming.Category.CONFLICTING_FRAGMENT
        } finally {
            reassembler.reset()
        }
    }

    private fun rejectsDoctorQrTimeout(frames: List<EncodedQrFrame>): Boolean {
        if (frames.size < 2) return false
        val reassembler = QrReassembler()
        reassembler.push(frames[0].value, 0)
        return try {
            reassembler.push(frames[1].value, QrFraming.MAX_ASSEMBLY_AGE_MS + 1)
            false
        } catch (error: QrFraming.QrException) {
            error.category == QrFraming.Category.TIMEOUT
        } finally {
            reassembler.reset()
        }
    }

    private data class PendingAgreement(
        val token: UUID,
        val invoke: Invoke,
        val cancellation: CancellationSignal,
        val agreement: KeyAgreement,
        val ephemeralPublicKey: PublicKey,
        val probePublicKey: PublicKey,
        val stanza: TaggedRecipientCrypto.Stanza,
        val expectedFileKey: ByteArray,
        val verifiedRequest: OfflineEnvelopeCrypto.VerifiedRequest,
        val phoneSigning: KeyPair,
        val desktopSession: KeyPair,
        var timeout: Runnable? = null,
    )

    private data class PendingPhoneUnwrap(
        val token: UUID,
        val cancellation: CancellationSignal,
        val agreement: KeyAgreement,
        val ephemeralPublicKey: PublicKey,
        val identityPublicKey: PublicKey,
        val stanza: TaggedRecipientCrypto.Stanza,
        val request: OfflineEnvelopeCrypto.VerifiedRequest,
        val signedDeadline: SignedRequestDeadline,
        val requestFingerprint: String,
        val callerHint: String?,
        val desktopLabel: String,
        var deadlineUnixMs: Long? = null,
        var invoke: Invoke? = null,
        val streamSession: PhoneStreamSession?,
        val transport: RequestTransport,
        var timeout: Runnable? = null,
    ) {
        val streamFailureCategory get() = when (transport) {
            RequestTransport.WIFI -> WIFI_TRANSPORT_FAILURE
            RequestTransport.USB -> "usb_transport_failed"
            RequestTransport.QR -> null
        }

        fun presentation(phase: String, deadline: Long) =
            RuntimeFeedback.Current(transport, desktopLabel, requestFingerprint, phase, deadline)
    }

    private class PendingLifecycle(
        val invoke: Invoke,
        val state: String,
        var dialog: AlertDialog? = null,
    )

    companion object {
        private const val AUTHENTICATION_TIMEOUT_MILLIS = 60_000L
        private const val WIFI_TRANSPORT_FAILURE = "wifi_transport_failed"
        private const val WIFI_STATE_DISABLED = "disabled"
        private const val WIFI_STATE_WAITING_FOR_PREREQUISITES = "waiting_for_prerequisites"
        private const val WIFI_STATE_LISTENING = "listening"
        private const val WIFI_STATE_HANDLING_REQUEST = "handling_request"
        private const val WIFI_STATE_SUSPENDED = "suspended"
        private const val WIFI_SUSPENDED_RECHECK_MILLIS = 1_000L
        private const val WIFI_LOCAL_HANDOFF_ATTEMPTS = 10
        private const val WIFI_LOCAL_HANDOFF_RETRY_MILLIS = 100L

        private object BiometricManagerCompat {
            const val STRONG = 0x000F
        }

        private fun hasKeyAgreementCryptoObject(): Boolean = try {
            BiometricPrompt.CryptoObject::class.java.getConstructor(KeyAgreement::class.java)
            BiometricPrompt.CryptoObject::class.java.getMethod("getKeyAgreement")
            true
        } catch (_: ReflectiveOperationException) {
            false
        }

        internal fun isP256PublicKey(key: PublicKey): Boolean {
            val ecKey = key as? ECPublicKey ?: return false
            val field = ecKey.params.curve.field as? ECFieldFp ?: return false
            val point = ecKey.w
            if (field.fieldSize != 256 || ecKey.params.cofactor != 1) return false
            if (point.affineX.signum() < 0 || point.affineX >= field.p) return false
            if (point.affineY.signum() < 0 || point.affineY >= field.p) return false
            val left = point.affineY.modPow(java.math.BigInteger.TWO, field.p)
            val right = point.affineX.modPow(java.math.BigInteger.valueOf(3), field.p)
                .add(ecKey.params.curve.a.multiply(point.affineX))
                .add(ecKey.params.curve.b)
                .mod(field.p)
            return left == right
        }

        private fun agreementReport(
            authenticated: Boolean,
            match: Boolean,
            error: String?,
        ): JSObject = JSObject().apply {
            put("recipientProtocol", TaggedRecipientCrypto.STANZA_TAG_V2)
            put("authenticated", authenticated)
            put("agreementMatch", match)
            put("responseEnvelopeMatch", match)
            put("errorCategory", error)
        }

        private fun pairingOfferScanReport(
            scannerStarted: Boolean,
            messageVerified: Boolean,
            desktopLabel: String?,
            offerFingerprint: String?,
            framesAccepted: Int,
            error: String?,
        ): JSObject = JSObject().apply {
            put("scannerStarted", scannerStarted)
            put("messageVerified", messageVerified)
            put("desktopLabel", desktopLabel)
            put("offerFingerprint", offerFingerprint)
            put("framesAccepted", framesAccepted)
            put("errorCategory", error)
        }

        private fun phonePairingReport(
            paired: Boolean,
            desktopLabel: String?,
            transcriptFingerprint: String?,
            errorCategory: String?,
        ): JSObject = JSObject().apply {
            put("paired", paired)
            put("desktopLabel", desktopLabel)
            put("transcriptFingerprint", transcriptFingerprint)
            put("errorCategory", errorCategory)
        }

        private fun phoneUnwrapReport(
            authenticated: Boolean,
            responseDisplayed: Boolean,
            requestFingerprint: String?,
            errorCategory: String?,
        ): JSObject = JSObject().apply {
            put("authenticated", authenticated)
            put("responseDisplayed", responseDisplayed)
            put("requestFingerprint", requestFingerprint)
            put("errorCategory", errorCategory)
        }

        private const val RESPONSE_QR_CHUNK_BYTES = 120

        internal fun authenticationErrorCategory(errorCode: Int): String = when (errorCode) {
            BiometricPrompt.BIOMETRIC_ERROR_USER_CANCELED,
            BiometricPrompt.BIOMETRIC_ERROR_CANCELED,
            -> "user_cancelled"
            BiometricPrompt.BIOMETRIC_ERROR_TIMEOUT -> "authentication_timeout"
            else -> "authentication_failed"
        }

        internal fun authenticationFailureDisposition(): AuthenticationFailureDisposition =
            AuthenticationFailureDisposition.KEEP_PENDING
    }
}

internal enum class AuthenticationFailureDisposition {
    KEEP_PENDING,
    TERMINATE,
}
