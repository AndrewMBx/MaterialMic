package io.github.andrewmbx.materialmic.ui

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Outline
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathMeasure
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.vector.PathParser
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.LayoutDirection
import kotlin.math.atan2
import kotlin.math.cos
import kotlin.math.hypot
import kotlin.math.sin

/**
 * The two shapes of the Material Mic logo: the nine-sided cookie (turning while the microphone is
 * live) and the sun (resting when it is not). Each is stored as "how far from the middle at each
 * angle", so one can melt into the other and either can turn.
 */
internal object LogoShapes {
    private const val BINS = 720
    private const val CENTER_X = 128f
    private const val CENTER_Y = 384f

    /** The sun looks the same every 45 degrees, so it can rest at any of these. */
    const val REST_STEP = (Math.PI / 4).toFloat()

    private val cookie: FloatArray by lazy { profile(COOKIE_D, -26f, 0f) }
    private val sun: FloatArray by lazy { profile(SUNNY_D, -26f, -606f) }

    /** The biggest distance from the middle of either shape (design units). */
    val reach: Float by lazy { maxOf(cookie.max(), sun.max()) }

    private fun profile(d: String, dx: Float, dy: Float): FloatArray {
        val path = PathParser().parsePathString(d).toPath()
        val measure = PathMeasure().apply { setPath(path, true) }
        val out = FloatArray(BINS)
        val samples = 8000
        for (k in 0 until samples) {
            val p = measure.getPosition(measure.length * k / samples)
            val x = p.x + dx - CENTER_X
            val y = p.y + dy - CENTER_Y
            var a = atan2(y, x)
            if (a < 0f) a += (2 * Math.PI).toFloat()
            val bin = ((a / (2 * Math.PI.toFloat())) * BINS).toInt().coerceIn(0, BINS - 1)
            out[bin] = maxOf(out[bin], hypot(x, y))
        }
        // A few bins can fall between two samples; take the value of their neighbours.
        for (i in 0 until BINS) {
            if (out[i] == 0f) out[i] = (out[(i + BINS - 1) % BINS] + out[(i + 1) % BINS]) / 2f
        }
        return out
    }

    private fun at(profile: FloatArray, angle: Float): Float {
        val turn = (2 * Math.PI).toFloat()
        val x = ((angle % turn) + turn) % turn / turn * BINS
        val i = x.toInt() % BINS
        val f = x - x.toInt()
        return profile[i] * (1f - f) + profile[(i + 1) % BINS] * f
    }

    /**
     * The shape between the cookie ([morph] 0) and the sun (1), turned by [angle] radians, centered
     * on ([cx], [cy]) and [scale] times the design's size.
     */
    fun path(morph: Float, angle: Float, cx: Float, cy: Float, scale: Float): Path {
        val m = morph.coerceIn(0f, 1f)
        val path = Path()
        val n = 240
        for (k in 0..n) {
            val a = k.toFloat() / n * (2 * Math.PI).toFloat()
            val r = (at(cookie, a - angle) * (1f - m) + at(sun, a - angle) * m) * scale
            val x = cx + r * cos(a)
            val y = cy + r * sin(a)
            if (k == 0) path.moveTo(x, y) else path.lineTo(x, y)
        }
        path.close()
        return path
    }
}

/** The cookie / sun as a clip or background shape that fills the box it is given. */
internal class LogoShape(private val morph: Float = 0f, private val angle: Float = 0f) : Shape {
    override fun createOutline(size: Size, layoutDirection: LayoutDirection, density: Density): Outline {
        val scale = size.minDimension / 2f / LogoShapes.reach
        return Outline.Generic(LogoShapes.path(morph, angle, size.width / 2f, size.height / 2f, scale))
    }
}

/** The cookie / sun drawn in a color. */
@Composable
internal fun LogoBlob(morph: Float, angle: Float, color: Color, modifier: Modifier = Modifier) {
    Canvas(modifier.fillMaxSize()) {
        val scale = size.minDimension / 2f / LogoShapes.reach
        drawPath(LogoShapes.path(morph, angle, size.width / 2f, size.height / 2f, scale), color)
    }
}
