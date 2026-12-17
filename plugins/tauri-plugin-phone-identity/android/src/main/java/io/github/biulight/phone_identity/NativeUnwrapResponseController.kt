package io.github.biulight.phone_identity

import android.app.Activity
import android.app.Dialog
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.widget.Button
import android.widget.LinearLayout
import android.widget.TextView

internal data class PreparedUnwrapResponse(
    val requestFingerprint: String,
    val responseFrames: List<EncodedQrFrame>,
)

/** Presents opaque response frames without exposing protocol bytes to the WebView. */
internal class NativeUnwrapResponseController(
    private val activity: Activity,
    private val prepared: PreparedUnwrapResponse,
    val current: RuntimeFeedback.Current,
    private val deadline: SignedRequestDeadline,
    private val onComplete: () -> Unit,
    private val onFailure: (String) -> Unit,
) {
    private val language = activity.presentationLanguage()
    private val handler = Handler(Looper.getMainLooper())
    private var dialog: Dialog? = null
    private var image: ResponseQrView? = null
    private var frameIndex = 0
    private var terminal = false
    private val displayEnd = SystemClock.elapsedRealtime() + 300_000L
    private fun remaining(): Long {
        val elapsed = SystemClock.elapsedRealtime()
        return minOf(deadline.remaining(System.currentTimeMillis(), elapsed), (displayEnd - elapsed).coerceAtLeast(0L))
    }

    private var countdown: TextView? = null
    private val advance = object : Runnable {
        override fun run() {
            if (terminal) return
            try {
                val left = remaining()
                if (left == 0L) return fail("response_timeout")
                renderFrame()
                val seconds = (left + 999) / 1_000
                countdown?.text = language.text("Expires in $seconds s", "剩余 $seconds 秒")
                handler.postDelayed(this, FRAME_INTERVAL_MS)
            } catch (_: Exception) {
                fail("response_qr_failed")
            }
        }
    }
    private val timeout = Runnable { fail("response_timeout") }

    fun start() {
        if (remaining() == 0L) return fail("response_timeout")
        if (prepared.responseFrames.isEmpty()) return fail("response_qr_failed")
        val root = LinearLayout(activity).apply {
            orientation = LinearLayout.VERTICAL
            gravity = Gravity.CENTER_HORIZONTAL
            setPadding(0, 56, 0, 56)
            setBackgroundColor(Color.WHITE)
        }
        root.addView(TextView(activity).apply {
            setPadding(40, 0, 40, 0)
            text = language.text("Scan this one-time unwrap response on the desktop", "请用电脑扫描这次解密的响应码")
            textSize = 21f
            setTextColor(Color.BLACK)
            gravity = Gravity.CENTER
        })
        countdown = TextView(activity).also {
            it.setTextColor(Color.DKGRAY)
            root.addView(it)
        }
        val qr = ResponseQrView(activity, ResponseQrSequence(prepared.responseFrames))
        image = qr
        root.addView(qr, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f))
        root.addView(TextView(activity).apply {
            setPadding(40, 0, 40, 0)
            text = language.text("Request fingerprint: ", "请求指纹：") + prepared.requestFingerprint
            textSize = 14f
            setTextColor(Color.DKGRAY)
            gravity = Gravity.CENTER
            setTextIsSelectable(false)
        })
        root.addView(Button(activity).apply {
            layoutParams = actionLayout()
            val received = language.text("Desktop received response", "电脑已收到响应")
            val tooSmall = language.text("Enlarge window for QR", "请放大窗口以显示二维码")
            text = tooSmall
            isEnabled = false
            qr.addOnLayoutChangeListener { _, _, _, _, _, _, _, _, _ ->
                val fits = qr.fits()
                if (isEnabled != fits) {
                    isEnabled = fits
                    text = if (fits) received else tooSmall
                }
            }
            setOnClickListener { complete() }
        })
        root.addView(Button(activity).apply {
            layoutParams = actionLayout()
            text = language.text("Cancel", "取消")
            setOnClickListener { fail("user_cancelled") }
        })
        dialog = Dialog(activity, android.R.style.Theme_Material_Light_NoActionBar_Fullscreen).apply {
            setContentView(root)
            setCancelable(false)
            show()
        }
        handler.postDelayed(timeout, remaining())
        advance.run()
    }

    fun cancel() = fail("left_foreground")

    private fun actionLayout() = LinearLayout.LayoutParams(
        ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT,
    ).apply { setMargins(40, 0, 40, 0) }

    fun failPresentation() = fail("response_qr_failed")

    private fun complete() {
        if (terminal) return
        if (remaining() == 0L) return fail("response_timeout")
        if (image?.fits() != true) return failPresentation()
        finish()
        onComplete()
    }

    private fun fail(category: String) {
        if (terminal) return
        finish()
        onFailure(category)
    }

    private fun finish() {
        terminal = true
        handler.removeCallbacks(advance)
        handler.removeCallbacks(timeout)
        image?.sequence = null
        image = null
        countdown = null
        dialog?.dismiss()
        dialog = null
    }

    private fun renderFrame() {
        image?.frameIndex = frameIndex
        frameIndex = (frameIndex + 1) % prepared.responseFrames.size
    }

    companion object {
        private const val FRAME_INTERVAL_MS = 250L
    }
}

private class ResponseQrView(activity: Activity, var sequence: ResponseQrSequence?) : View(activity) {
    private val black = Paint(0).apply { color = Color.BLACK }
    var frameIndex = 0
        set(value) {
            field = value
            invalidate()
        }

    fun fits() = sequence?.fits(width, height) == true

    override fun onDraw(canvas: Canvas) {
        val matrix = sequence?.symbol(frameIndex, width, height) ?: return
        drawResponseQr(matrix, width, height) { left, top, right, bottom ->
            canvas.drawRect(left.toFloat(), top.toFloat(), right.toFloat(), bottom.toFloat(), black)
        }
    }
}
