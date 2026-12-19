package io.github.biulight.phone_identity

import android.app.Activity
import android.app.Dialog
import android.content.res.Configuration
import android.content.res.ColorStateList
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.LinearGradient
import android.graphics.Paint
import android.graphics.Path
import android.graphics.Shader
import android.graphics.Typeface
import android.graphics.drawable.ColorDrawable
import android.graphics.drawable.GradientDrawable
import android.graphics.drawable.RippleDrawable
import android.view.Gravity
import android.view.View
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.view.Window
import android.view.WindowManager
import android.widget.Button
import android.widget.FrameLayout
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView
import androidx.core.view.ViewCompat
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import java.util.Locale
import kotlin.math.roundToInt

/** App colors are fixed here. Neither label nor styling from the caller can change the actions. */
internal class PairingViews(
    private val activity: Activity,
    theme: String?,
    sequence: ResponseQrSequence?,
    label: String,
    grouped: String,
    onConfirm: () -> Unit,
    onCancel: () -> Unit,
) {
    private val language = activity.presentationLanguage()
    private val dark = when (theme) {
        "dark" -> true
        "light" -> false
        else -> activity.resources.configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK ==
            Configuration.UI_MODE_NIGHT_YES
    }
    private fun color(light: String, night: String) = Color.parseColor(if (dark) night else light)
    private val ink = color("#0c1821", "#f6faff")
    private val sub = color("#4d5c6a", "#adbdcc")
    private val accent = color("#007e75", "#5bf4ee")
    private fun dp(value: Int) = (activity.resources.displayMetrics.density * value).roundToInt()
    private fun rounded(fill: Int, radius: Int) = GradientDrawable().apply {
        setColor(fill)
        cornerRadius = dp(radius).toFloat()
    }

    private val dialog = Dialog(activity, android.R.style.Theme_Translucent_NoTitleBar)
    private val qr = sequence?.let { ResponseQrView(activity, it) }
    private val column = object : LinearLayout(activity) {
        override fun onMeasure(widthMeasureSpec: Int, heightMeasureSpec: Int) {
            val limit = dp(if (qr == null) 410 else 510)
            val width = minOf(MeasureSpec.getSize(widthMeasureSpec), limit)
            super.onMeasure(MeasureSpec.makeMeasureSpec(width, MeasureSpec.EXACTLY), heightMeasureSpec)
        }
    }.apply {
        orientation = LinearLayout.VERTICAL
        gravity = Gravity.CENTER_HORIZONTAL
        setPadding(dp(18), dp(18), dp(18), dp(10))
    }
    private fun add(child: View, gap: Int = 0) {
        column.addView(child, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply {
            topMargin = dp(gap)
        })
    }

    private fun text(value: String, size: Float, tint: Int = ink, bold: Boolean = false) =
        TextView(activity).apply {
            text = value
            textSize = size
            gravity = Gravity.CENTER
            setTextColor(tint)
            if (bold) setTypeface(Typeface.DEFAULT, Typeface.BOLD)
        }

    private fun action(title: String, primary: Boolean, click: () -> Unit) = Button(activity).apply {
        isAllCaps = false
        text = title
        textSize = 17f
        setTypeface(Typeface.DEFAULT, Typeface.BOLD)
        setTextColor(if (primary) color("#ffffff", "#042126") else accent)
        stateListAnimator = null
        backgroundTintList = null
        val shape = rounded(Color.TRANSPARENT, 16)
        if (primary) shape.colors = intArrayOf(color("#008775", "#50f9e3"), color("#007c73", "#48e5fb"))
        shape.orientation = GradientDrawable.Orientation.LEFT_RIGHT
        background = RippleDrawable(ColorStateList.valueOf(0x26008080), shape, rounded(Color.WHITE, 16))
        minHeight = dp(if (primary) 53 else 48)
        setPadding(dp(8), dp(9), dp(8), dp(9))
        filterTouchesWhenObscured = true
        setOnClickListener { click() }
    }

    val fingerprint = text(grouped, 18f).apply {
        typeface = Typeface.MONOSPACE
        breakStrategy = android.text.Layout.BREAK_STRATEGY_BALANCED
        textDirection = View.TEXT_DIRECTION_LTR
        setLineSpacing(dp(4).toFloat(), 1f)
        setPadding(dp(6), dp(12), dp(6), dp(12))
        background = rounded(color("#eef5f9", "#263642"), 14)
    }
    private val countdown = text("", 14f, sub)

    init {
        val window = requireNotNull(dialog.window)
        window.requestFeature(Window.FEATURE_NO_TITLE)
        window.setBackgroundDrawable(ColorDrawable(Color.TRANSPARENT))
        window.addFlags(WindowManager.LayoutParams.FLAG_DRAWS_SYSTEM_BAR_BACKGROUNDS)
        WindowCompat.setDecorFitsSystemWindows(window, false)
        @Suppress("DEPRECATION")
        window.apply {
            statusBarColor = Color.TRANSPARENT
            navigationBarColor = Color.TRANSPARENT
        }
        val root = FrameLayout(activity)
        ViewCompat.setOnApplyWindowInsetsListener(root) { view, insets ->
            val safe = insets.getInsets(WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.displayCutout())
            view.setPadding(safe.left, safe.top, safe.right, safe.bottom)
            insets
        }
        val scroll = ScrollView(activity).apply { isFillViewport = true }
        val container = FrameLayout(activity)
        if (qr == null) {
            root.setBackgroundColor(0x66051422)
            container.setPadding(dp(14), dp(14), dp(14), dp(14))
            column.background = rounded(color("#f9fcff", "#16232f"), 24).apply {
                setStroke(dp(1), color("#e3ecf6", "#34414d"))
            }
            add(text(language.text("Compare pairing fingerprint", "核对配对指纹"), 22f, bold = true))
        } else {
            root.background = GradientDrawable(GradientDrawable.Orientation.TL_BR, intArrayOf(
                color("#eaf5ff", "#09151f"), color("#f9fdff", "#071016"), color("#eef5ff", "#0b1822"),
            ))
            val header = FrameLayout(activity)
            val heading = text(language.text("QR pairing", "二维码配对"), 19f, bold = true)
            heading.setPadding(dp(48), 0, dp(48), 0)
            header.addView(heading, FrameLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT, Gravity.CENTER))
            val back = action("←", false, onCancel).apply {
                contentDescription = language.text("Cancel pairing", "取消配对")
                textSize = 23f
                setTextColor(ink)
            }
            header.addView(back, FrameLayout.LayoutParams(dp(48), WRAP_CONTENT, Gravity.START))
            add(header)
            add(text(language.text("Scan this code with your computer", "请用电脑扫描下方二维码"), 19f, bold = true), 12)
            // The square card alone determines height inside the vertical scroll view.
            val area = aurora()
            val card = object : FrameLayout(activity) {
                override fun onMeasure(widthMeasureSpec: Int, heightMeasureSpec: Int) {
                    val size = minOf(dp(264), MeasureSpec.getSize(widthMeasureSpec))
                    val exact = MeasureSpec.makeMeasureSpec(size, MeasureSpec.EXACTLY)
                    super.onMeasure(exact, exact)
                }
            }
            card.background = rounded(Color.WHITE, 16)
            card.setPadding(dp(10), dp(10), dp(10), dp(10))
            card.addView(qr, MATCH_PARENT, MATCH_PARENT)
            area.addView(card, FrameLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT, Gravity.CENTER))
            add(area, 16)
        }

        val device = LinearLayout(activity).apply { gravity = Gravity.CENTER }
        device.addView(laptop(), dp(40), dp(40))
        val detail = LinearLayout(activity).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(dp(10), 0, 0, 0)
        }
        detail.addView(text(displayHint(label).ifBlank { language.text("Computer", "电脑") }, 17f, bold = true).apply {
            gravity = Gravity.START
            maxLines = 2
            ellipsize = android.text.TextUtils.TruncateAt.END
        })
        detail.addView(text(language.text("Name is for reference only", "电脑名称仅供参考"), 13f, sub).apply {
            gravity = Gravity.START
        })
        device.addView(detail)
        add(device, 16)
        add(if (qr == null) text(language.text(
            "Compare all 64 characters on both devices. Confirm only if they match.",
            "请逐位核对电脑和手机上的指纹\n全部一致后再确认",
        ), 15f, sub) else text(language.text(
            "After scanning, compare all 64 characters", "扫码后，请核对两端完整指纹",
        ), 16f, bold = true), 16)
        add(fingerprint, 12)
        val timer = LinearLayout(activity).apply { gravity = Gravity.CENTER }
        timer.addView(object : View(activity) {
            private val pen = Paint(Paint.ANTI_ALIAS_FLAG).apply {
                color = sub
                style = Paint.Style.STROKE
                strokeWidth = resources.displayMetrics.density * 1.5f
                strokeCap = Paint.Cap.ROUND
            }
            override fun onDraw(canvas: Canvas) {
                val r = width / 2f
                canvas.drawCircle(r, r, r * 0.84f, pen)
                canvas.drawLine(r, r * 0.53f, r, r, pen)
                canvas.drawLine(r, r, r * 1.36f, r * 1.2f, pen)
            }
        }, dp(17), dp(17))
        countdown.setPadding(dp(6), 0, 0, 0)
        timer.addView(countdown)
        add(timer, 14)
        val confirm = action(language.text("Fingerprints match · Pair", "指纹一致，确认配对"), true, onConfirm)
        qr?.bindAction(confirm)
        add(confirm, 14)
        add(action(language.text("Cancel pairing", "取消配对"), false, onCancel), 3)

        container.addView(column, FrameLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT, Gravity.CENTER))
        scroll.addView(container, MATCH_PARENT, WRAP_CONTENT)
        root.addView(scroll, MATCH_PARENT, MATCH_PARENT)
        dialog.setContentView(root)
        dialog.setCanceledOnTouchOutside(false)
        dialog.setOnCancelListener { onCancel() }
        dialog.setOnDismissListener { onCancel() }
        window.setLayout(MATCH_PARENT, MATCH_PARENT)
    }

    fun show() {
        dialog.show()
        dialog.window?.let { window ->
            WindowCompat.getInsetsController(window, window.decorView).apply {
                isAppearanceLightStatusBars = !dark
                isAppearanceLightNavigationBars = !dark
            }
        }
    }

    fun ready() = dialog.isShowing && fingerprint.isShown && qr?.fits() != false
    fun showFrame(index: Int) { qr?.frameIndex = index }

    fun updateCountdown(seconds: Long) {
        countdown.text = language.text("Time left on this phone ", "本机确认剩余 ") +
            String.format(Locale.ROOT, "%02d:%02d", seconds / 60, seconds % 60)
    }

    fun dismiss() {
        qr?.sequence = null
        dialog.dismiss()
    }

    private fun laptop() = object : View(activity) {
        private val pen = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            color = accent
            style = Paint.Style.STROKE
            strokeWidth = dp(2).toFloat()
            strokeCap = Paint.Cap.ROUND
        }
        override fun onDraw(canvas: Canvas) {
            val u = width / 40f
            canvas.drawRoundRect(5*u, 6*u, 35*u, 28*u, 3*u, 3*u, pen)
            canvas.drawLine(2*u, 32*u, 38*u, 32*u, pen)
        }
    }

    private fun aurora() = object : FrameLayout(activity) {
        init { setWillNotDraw(false) }
        override fun onDraw(canvas: Canvas) {
            val pen = Paint(Paint.ANTI_ALIAS_FLAG).apply {
                style = Paint.Style.STROKE
                strokeWidth = resources.displayMetrics.density * 0.6f
                shader = LinearGradient(0f, 0f, width.toFloat(), 0f,
                    0x6619ddbd, 0x6660b1f4, Shader.TileMode.CLAMP)
            }
            val path = Path()
            val w = width.toFloat()
            val h = height.toFloat()
            repeat(24) { i ->
                val n = i / 23f
                path.rewind()
                path.moveTo(0f, h * (.46f + .14f*n))
                path.cubicTo(.27f*w, h*(.18f + .8f*n), .66f*w, h*(.99f - .7f*n), w, h*(.32f + .22f*n))
                canvas.drawPath(path, pen)
            }
        }
    }
}
