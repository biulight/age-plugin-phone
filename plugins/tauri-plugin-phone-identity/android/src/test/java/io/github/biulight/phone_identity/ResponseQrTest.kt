package io.github.biulight.phone_identity

import com.google.zxing.BarcodeFormat
import com.google.zxing.BinaryBitmap
import com.google.zxing.PlanarYUVLuminanceSource
import com.google.zxing.common.HybridBinarizer
import com.google.zxing.qrcode.QRCodeReader
import com.google.zxing.qrcode.QRCodeWriter
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class ResponseQrTest {
    @Test
    fun resizingNeverShowsOnlyTheShortFinalFragment() {
        val frames = QrFraming.fragment(ByteArray(261) { it.toByte() }, 120)
        val sequence = ResponseQrSequence(frames)
        val short = responseQrSymbol(frames.last()).width
        val full = frames.maxOf { responseQrSymbol(it).width }
        assertTrue(short < full)
        for ((width, height) in listOf(0 to full, full to short, short to full)) {
            assertFalse(sequence.fits(width, height))
            for (i in frames.indices) assertNull(sequence.symbol(i, width, height))
        }
        assertTrue(sequence.fits(full, full))
        for (i in frames.indices) {
            assertTrue(sequence.symbol(i, full, full) == responseQrSymbol(frames[i]))
        }
    }

    @Test
    fun coverAndInnerViewsUseTheShortSideAndDecodeEveryFrame() {
        val frames = QrFraming.fragment(ByteArray(261) { it.toByte() }, 120)
        assertEquals(3, frames.size)
        for (frame in frames) {
            val symbol = responseQrSymbol(frame)
            val box = symbol.enclosingRectangle
            assertEquals(4, box[0])
            assertEquals(4, box[1])
            assertEquals(symbol.width - 8, box[2])
            assertEquals(symbol.height - 8, box[3])
            for ((width, height) in listOf(1080 to 1600, 1968 to 1273, 719 to 719)) {
                val pixels = ByteArray(width * height) { -1 }
                var minX = width
                var minY = height
                var maxX = 0
                var maxY = 0
                drawResponseQr(symbol, width, height) { left, top, right, bottom ->
                    minX = minOf(minX, left)
                    minY = minOf(minY, top)
                    maxX = maxOf(maxX, right)
                    maxY = maxOf(maxY, bottom)
                    for (row in top until bottom) pixels.fill(0, row * width + left, row * width + right)
                }
                val side = minOf(width, height)
                val margin = (4 * side + symbol.width / 2) / symbol.width
                assertEquals((width - side) / 2 + margin, minX)
                assertEquals((height - side) / 2 + margin, minY)
                assertEquals(side - 2 * margin, maxX - minX)
                assertEquals(side - 2 * margin, maxY - minY)
                if (width == 1080) {
                    val old = QRCodeWriter().encode(frame.value, BarcodeFormat.QR_CODE, 768, 768)
                    assertTrue(maxX - minX > old.enclosingRectangle[2] * (width - 80) / 768)
                }
                val source = PlanarYUVLuminanceSource(pixels, width, height, 0, 0, width, height, false)
                val decoded = QRCodeReader().decode(BinaryBitmap(HybridBinarizer(source)))
                assertTrue(decoded.text == frame.value)
            }
        }
    }
}
