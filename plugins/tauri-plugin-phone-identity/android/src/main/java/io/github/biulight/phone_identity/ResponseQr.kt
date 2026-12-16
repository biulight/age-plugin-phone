package io.github.biulight.phone_identity

import com.google.zxing.BarcodeFormat
import com.google.zxing.EncodeHintType
import com.google.zxing.common.BitMatrix
import com.google.zxing.qrcode.QRCodeWriter

// Ask for one cell per module, including exactly four white modules on every side.
internal fun responseQrSymbol(frame: EncodedQrFrame): BitMatrix =
    QRCodeWriter().encode(frame.value, BarcodeFormat.QR_CODE, 0, 0, mapOf(EncodeHintType.MARGIN to 4))

// A short final fragment can fit even when the other frames cannot.
// Encode once per response and size the whole sequence together.
internal class ResponseQrSequence(frames: List<EncodedQrFrame>) {
    private val symbols = frames.map(::responseQrSymbol)
    private val requiredSide = symbols.maxOf { it.width }

    fun fits(width: Int, height: Int) = minOf(width, height) >= requiredSide

    fun symbol(index: Int, width: Int, height: Int): BitMatrix? =
        if (fits(width, height)) symbols[index] else null
}

// Fit the current view, including after a fold. Round shared edges once so
// adjacent cells meet exactly even when the side isn't a multiple of the grid.
internal inline fun drawResponseQr(
    symbol: BitMatrix,
    width: Int,
    height: Int,
    fill: (Int, Int, Int, Int) -> Unit,
) {
    val side = minOf(width, height)
    val modules = symbol.width
    if (side < modules) return
    val left = (width - side) / 2
    val top = (height - side) / 2
    val edge = IntArray(modules + 1) { (it * side + modules / 2) / modules }
    for (y in 0 until modules) {
        var x = 0
        while (x < modules) {
            if (!symbol[x, y]) {
                x++
                continue
            }
            val start = x
            while (x < modules && symbol[x, y]) x++
            fill(left + edge[start], top + edge[y], left + edge[x], top + edge[y + 1])
        }
    }
}
