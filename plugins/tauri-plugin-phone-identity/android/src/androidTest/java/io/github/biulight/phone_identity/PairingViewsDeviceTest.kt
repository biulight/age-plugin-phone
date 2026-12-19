package io.github.biulight.phone_identity

import android.app.Activity
import android.view.ViewGroup
import android.widget.Button
import androidx.core.view.descendants
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class PairingViewsDeviceTest {
    @Test
    fun confirmationFollowsWholeSequenceAcrossResize() {
        val frames = QrFraming.fragment(ByteArray(261) { it.toByte() }, 120)
        val full = frames.maxOf { responseQrSymbol(it).width }
        val short = responseQrSymbol(frames.last()).width
        assertTrue(short < full)
        ActivityScenario.launch(Activity::class.java).use { scenario ->
            scenario.onActivity { activity ->
                var cancelled = false
                val ui = PairingViews(
                    activity, "light", ResponseQrSequence(frames), "Test",
                    PairingPresentation("0".repeat(64), 0).grouped,
                    onConfirm = { error("unexpected confirmation") },
                    onCancel = { cancelled = true },
                )
                ui.show()
                try {
                    val views = (ui.fingerprint.rootView as ViewGroup).descendants
                    val qr = views.filterIsInstance<ResponseQrView>().single()
                    val buttons = views.filterIsInstance<Button>().toList()
                    val confirm = buttons.single { !it.isEnabled }
                    val hint = activity.presentationLanguage().text("Enlarge window for QR", "请放大窗口以显示二维码")
                    assertEquals(hint, confirm.text.toString())
                    qr.layout(0, 0, full, full)
                    assertTrue(confirm.isEnabled)
                    val title = confirm.text.toString()
                    assertTrue(title.isNotBlank() && title != hint)
                    ui.showFrame(frames.lastIndex)
                    qr.layout(0, 0, short, short)
                    assertFalse(confirm.isEnabled)
                    assertFalse(ui.ready())
                    assertEquals(hint, confirm.text.toString())
                    qr.layout(0, 0, full, full)
                    assertTrue(confirm.isEnabled)
                    assertEquals(title, confirm.text.toString())
                    assertFalse(cancelled)
                    qr.layout(0, 0, full, full - 1)
                    assertFalse(confirm.isEnabled)
                    val cancel = buttons.single { it !== confirm && it.contentDescription == null }
                    assertTrue(cancel.isEnabled)
                    cancel.performClick()
                    assertTrue(cancelled)
                } finally {
                    ui.dismiss()
                }
            }
        }
    }
}
