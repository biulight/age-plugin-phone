package io.github.biulight.phone_identity

import android.app.Activity
import android.graphics.Color
import android.os.Handler
import android.os.SystemClock
import android.view.Gravity
import android.view.ViewGroup
import android.widget.FrameLayout
import android.widget.TextView
import java.security.MessageDigest

/** Local correlation only. Never send the code, treat it as authorization or retain the request. */
internal class WifiReplayNotice private constructor(val code: String, private val started: Long) {
    fun remainingMillis(now: Long): Long = (20_000L - (now - started)).coerceIn(0L, 20_000L)

    companion object {
        fun fromFailure(error: Exception, sessionId: ByteArray, request: ByteArray, now: Long): WifiReplayNotice? {
            if (error !is PairingStateStore.PairingStateException ||
                error.category != PairingStateStore.Category.REPLAY
            ) return null
            val digest = MessageDigest.getInstance("SHA-256")
            digest.update("age-plugin-phone/local-replay/v1\u0000".toByteArray(Charsets.US_ASCII))
            digest.update(sessionId)
            val code = digest.digest(request).take(5).joinToString("") { "%02x".format(it.toInt() and 255) }
            return WifiReplayNotice(code, now)
        }
    }
}

/** A non-interactive activity view. No toast, notification, WebView event or last-request entry. */
internal class WifiReplayBanner(private val activity: Activity, private val handler: Handler) {
    @Volatile private var generation = 0L
    private var view: TextView? = null
    private val remove = Runnable {
        view?.let { (it.parent as? ViewGroup)?.removeView(it) }
        view = null
    }

    // Calls are ordered by the plugin's state lock. Only the main thread touches views.
    fun clear() {
        generation++
        handler.removeCallbacks(remove)
        if (handler.looper.isCurrentThread) remove.run() else handler.post(remove)
    }

    fun show(notice: WifiReplayNotice, stillCurrent: () -> Boolean) {
        val expected = generation
        handler.post {
            val remaining = notice.remainingMillis(SystemClock.elapsedRealtime())
            if (remaining == 0L || !stillCurrent() || generation != expected ||
                activity.isFinishing || activity.isDestroyed
            ) return@post
            runCatching {
                handler.removeCallbacks(remove)
                remove.run()
                val label = activity.presentationLanguage().text("Wi-Fi replay rejected", "已拒绝 Wi-Fi 重放请求")
                val unit = activity.resources.displayMetrics.density
                val padding = (12 * unit).toInt()
                val banner = TextView(activity).apply {
                    isSaveEnabled = false
                    gravity = Gravity.CENTER
                    text = "$label\n" + notice.code
                    setTextColor(Color.WHITE)
                    setBackgroundColor(Color.rgb(32, 43, 54))
                    setPadding(padding, padding, padding, padding)
                }
                val size = ViewGroup.LayoutParams.WRAP_CONTENT
                val params = FrameLayout.LayoutParams(size, size, Gravity.BOTTOM or Gravity.CENTER_HORIZONTAL)
                params.bottomMargin = (80 * unit).toInt()
                view = banner
                activity.addContentView(banner, params)
                if (!handler.postDelayed(remove, remaining)) remove.run()
            }
        }
    }
}
