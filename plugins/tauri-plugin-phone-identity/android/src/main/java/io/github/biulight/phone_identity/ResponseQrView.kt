package io.github.biulight.phone_identity

import android.app.Activity
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.view.View
import android.widget.Button

internal class ResponseQrView(activity: Activity, var sequence: ResponseQrSequence?) : View(activity) {
    private val black = Paint(0).apply { color = Color.BLACK }
    var frameIndex = 0
        set(value) {
            field = value
            invalidate()
        }

    fun fits() = sequence?.fits(width, height) == true

    // A folded or resized window can fit the last frame but not the whole sequence.
    fun bindAction(button: Button) {
        val title = button.text
        val tooSmall = context.presentationLanguage().text("Enlarge window for QR", "请放大窗口以显示二维码")
        fun update() {
            val fits = fits()
            if (button.isEnabled == fits) return
            button.isEnabled = fits
            button.text = if (fits) title else tooSmall
        }
        update()
        addOnLayoutChangeListener { _, _, _, _, _, _, _, _, _ -> update() }
    }

    override fun onDraw(canvas: Canvas) {
        val matrix = sequence?.symbol(frameIndex, width, height) ?: return
        drawResponseQr(matrix, width, height) { left, top, right, bottom ->
            canvas.drawRect(left.toFloat(), top.toFloat(), right.toFloat(), bottom.toFloat(), black)
        }
    }
}
