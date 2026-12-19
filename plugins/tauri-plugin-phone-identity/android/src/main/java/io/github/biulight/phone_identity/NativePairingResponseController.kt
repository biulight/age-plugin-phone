package io.github.biulight.phone_identity

import android.app.Activity
import android.os.Handler
import android.os.Looper
import android.os.SystemClock

internal data class PreparedPhonePairing(
    val display: PairingConfirmationDisplay,
    val responseFrames: List<EncodedQrFrame>,
)

/** A single native owner for both layouts, their deadline and the verified transcript. */
internal class NativePairingResponseController(
    private val activity: Activity,
    private val prepared: PreparedPhonePairing,
    private val theme: String?,
    private val confirmation: PairingConfirmationCoordinator,
    private val onComplete: (CommittedPairingDisplay) -> Unit,
    private val onFailure: (String) -> Unit,
) {
    private val handler = Handler(Looper.getMainLooper())
    private var views: PairingViews? = null
    private lateinit var presentation: PairingPresentation
    private var terminal = false
    private var frameIndex = 0
    private var seconds = -1L

    fun start() {
        try {
            val qr = prepared.responseFrames.takeIf { it.isNotEmpty() }?.let(::ResponseQrSequence)
            presentation = PairingPresentation(prepared.display.transcriptFingerprint, SystemClock.elapsedRealtime())
            val ui = PairingViews(activity, theme, qr, prepared.display.desktopLabel, presentation.grouped,
                onConfirm = ::confirm, onCancel = { fail("user_cancelled") })
            views = ui
            ui.show()
            tick()
        } catch (_: Exception) {
            fail("response_qr_failed")
        }
    }

    private fun tick() {
        val ui = views ?: return
        val left = presentation.remainingSeconds(SystemClock.elapsedRealtime())
        if (left == 0L) return fail("confirmation_timeout")
        if (seconds != left) {
            seconds = left
            ui.updateCountdown(left)
        }
        val count = prepared.responseFrames.size
        if (count > 0) {
            ui.showFrame(frameIndex)
            frameIndex = (frameIndex + 1) % count
        }
        handler.postDelayed(::tick, if (count > 1) 250L else 1000L)
    }

    fun cancel() = fail("lifecycle_cancelled")

    private fun confirm() {
        if (terminal) return
        if (activity.isFinishing || activity.isDestroyed) return cancel()
        if (presentation.remainingSeconds(SystemClock.elapsedRealtime()) == 0L) return fail("confirmation_timeout")
        val ui = views ?: return
        if (!ui.ready()) return fail("response_qr_failed")
        val displayed = presentation.readDisplayed(ui.fingerprint.text.toString())
            ?: return fail("fingerprint_mismatch")
        val committed = try {
            confirmation.confirm(displayed, System.currentTimeMillis() / 1_000)
        } catch (error: PairingConfirmationSession.PairingConfirmationException) {
            val category = when (error.category) {
                PairingConfirmationSession.Category.FINGERPRINT_MISMATCH -> "fingerprint_mismatch"
                PairingConfirmationSession.Category.ALREADY_PAIRED -> "already_paired"
                else -> "pairing_storage_failed"
            }
            finish()
            onFailure(category)
            return
        }
        finish()
        onComplete(committed)
    }

    private fun fail(category: String) {
        if (terminal) return
        confirmation.cancel()
        finish()
        onFailure(category)
    }

    private fun finish() {
        terminal = true
        handler.removeCallbacksAndMessages(null)
        views?.dismiss()
        views = null
    }
}
