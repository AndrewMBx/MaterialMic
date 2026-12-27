package io.github.andrewmbx.materialmic.audio

import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.log10
import kotlin.math.max
import kotlin.math.min
import kotlin.math.pow
import kotlin.math.sin
import kotlin.math.sqrt

private const val RATE = 48_000.0

/** How much the bands that are on lift or cut at [hz] (dB): the same filters the PC uses. */
fun responseDb(bands: List<EqBand>, hz: Float): Float {
    var total = 0.0
    val w = 2 * PI * hz / RATE
    for (band in bands) {
        if (!band.on) continue
        val (b, a) = coefficients(band)
        fun power(x: DoubleArray): Double {
            val re = x[0] + x[1] * cos(w) + x[2] * cos(2 * w)
            val im = x[1] * sin(w) + x[2] * sin(2 * w)
            return re * re + im * im
        }
        total += 10 * log10(max(power(b) / max(power(a), 1e-12), 1e-12))
    }
    return total.toFloat()
}

/** The "audio EQ cookbook" coefficients of a band: (b0 b1 b2) and (a0 a1 a2). */
private fun coefficients(band: EqBand): Pair<DoubleArray, DoubleArray> {
    val hz = min(band.hz.toDouble(), RATE * 0.45)
    val shelf = band.kind == BandKind.LowShelf || band.kind == BandKind.HighShelf
    val q = if (shelf) max(band.q.toDouble(), 0.3) else band.q.toDouble()
    val w = 2 * PI * hz / RATE
    val c = cos(w)
    val alpha = sin(w) / (2 * q)
    val a = 10.0.pow(band.gain / 40.0)
    val k = 2 * sqrt(a) * alpha
    val plain = doubleArrayOf(1 + alpha, -2 * c, 1 - alpha)
    return when (band.kind) {
        BandKind.Bell -> doubleArrayOf(1 + alpha * a, -2 * c, 1 - alpha * a) to doubleArrayOf(1 + alpha / a, -2 * c, 1 - alpha / a)
        BandKind.LowShelf -> doubleArrayOf(
            a * ((a + 1) - (a - 1) * c + k), 2 * a * ((a - 1) - (a + 1) * c), a * ((a + 1) - (a - 1) * c - k),
        ) to doubleArrayOf((a + 1) + (a - 1) * c + k, -2 * ((a - 1) + (a + 1) * c), (a + 1) + (a - 1) * c - k)
        BandKind.HighShelf -> doubleArrayOf(
            a * ((a + 1) + (a - 1) * c + k), -2 * a * ((a - 1) + (a + 1) * c), a * ((a + 1) + (a - 1) * c - k),
        ) to doubleArrayOf((a + 1) - (a - 1) * c + k, 2 * ((a - 1) - (a + 1) * c), (a + 1) - (a - 1) * c - k)
        BandKind.HighPass -> doubleArrayOf((1 + c) / 2, -(1 + c), (1 + c) / 2) to plain
        BandKind.LowPass -> doubleArrayOf((1 - c) / 2, 1 - c, (1 - c) / 2) to plain
        BandKind.Notch -> doubleArrayOf(1.0, -2 * c, 1.0) to plain
    }
}
