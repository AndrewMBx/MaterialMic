package io.github.andrewmbx.materialmic.ui

import androidx.compose.material3.ColorScheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.ui.graphics.Color
import kotlin.math.atan2
import kotlin.math.cbrt
import kotlin.math.cos
import kotlin.math.hypot
import kotlin.math.pow
import kotlin.math.roundToInt
import kotlin.math.sin

/*
 * The colors of the app from one accent color, made the same way as in the PC receiver (in the
 * OKLCH color space), so both look alike. A gray accent makes a gray app.
 */

/** Hue (degrees) and chroma of an sRGB color (0xRRGGBB), in OKLCH. */
internal fun hueChroma(rgb: Int): Pair<Float, Float> {
    fun lin(v: Int): Float {
        val x = v / 255f
        return if (x <= 0.04045f) x / 12.92f else ((x + 0.055f) / 1.055f).pow(2.4f)
    }
    val r = lin((rgb shr 16) and 255)
    val g = lin((rgb shr 8) and 255)
    val b = lin(rgb and 255)
    val l = cbrt(0.41222147f * r + 0.53633255f * g + 0.051445995f * b)
    val m = cbrt(0.2119035f * r + 0.6806995f * g + 0.10739696f * b)
    val s = cbrt(0.08830246f * r + 0.28171885f * g + 0.6299787f * b)
    val a = 1.9779985f * l - 2.4285922f * m + 0.4505937f * s
    val b2 = 0.025904037f * l + 0.78277177f * m - 0.80867577f * s
    val hue = (Math.toDegrees(atan2(b2, a).toDouble()).toFloat() + 360f) % 360f
    return hue to hypot(a, b2)
}

/** How light a color looks (OKLab lightness, 0 to 1) of an sRGB color (0xRRGGBB). */
internal fun lightnessOf(rgb: Int): Float {
    fun lin(v: Int): Float {
        val x = v / 255f
        return if (x <= 0.04045f) x / 12.92f else ((x + 0.055f) / 1.055f).pow(2.4f)
    }
    val r = lin((rgb shr 16) and 255)
    val g = lin((rgb shr 8) and 255)
    val b = lin(rgb and 255)
    val l = cbrt(0.41222147f * r + 0.53633255f * g + 0.051445995f * b)
    val m = cbrt(0.2119035f * r + 0.6806995f * g + 0.10739696f * b)
    val s = cbrt(0.08830246f * r + 0.28171885f * g + 0.6299787f * b)
    return 0.2104542553f * l + 0.7936177850f * m - 0.0040720468f * s
}

private fun oklchToLinear(l: Float, c: Float, h: Float): FloatArray {
    val rad = Math.toRadians(h.toDouble())
    val a = c * cos(rad).toFloat()
    val b = c * sin(rad).toFloat()
    val l1 = l + 0.39633778f * a + 0.21580376f * b
    val m1 = l - 0.105561346f * a - 0.06385417f * b
    val s1 = l - 0.08948418f * a - 1.2914855f * b
    val l3 = l1 * l1 * l1
    val m3 = m1 * m1 * m1
    val s3 = s1 * s1 * s1
    return floatArrayOf(
        4.0767417f * l3 - 3.3077116f * m3 + 0.23096994f * s3,
        -1.268438f * l3 + 2.6097574f * m3 - 0.3413194f * s3,
        -0.004196086f * l3 - 0.7034186f * m3 + 1.7076147f * s3,
    )
}

/** A color from OKLCH. If it does not fit in sRGB, it gets less colorful until it does. */
internal fun oklch(l: Float, chroma: Float, h: Float): Color {
    var c = chroma
    var rgb = oklchToLinear(l, c, h)
    repeat(24) {
        if (rgb.all { it in -0.0005f..1.0005f }) return@repeat
        c *= 0.9f
        rgb = oklchToLinear(l, c, h)
    }
    if (c <= 0f) rgb = floatArrayOf(rgb[1], rgb[1], rgb[1])
    fun enc(v: Float): Float {
        val x = v.coerceIn(0f, 1f)
        val s = if (x <= 0.0031308f) x * 12.92f else 1.055f * x.pow(1f / 2.4f) - 0.055f
        return (s * 255f).roundToInt() / 255f
    }
    return Color(enc(rgb[0]), enc(rgb[1]), enc(rgb[2]))
}

/** The accent as a plain 0xFFRRGGBB number, for storing. */
internal fun accentOf(l: Float, chroma: Float, h: Float): Int {
    val c = oklch(l, chroma, h)
    val r = (c.red * 255f).roundToInt()
    val g = (c.green * 255f).roundToInt()
    val b = (c.blue * 255f).roundToInt()
    return (0xFF shl 24) or (r shl 16) or (g shl 8) or b
}

/** Below this chroma an accent has no color of its own: it is a gray. */
private const val NEUTRAL_CHROMA = 0.02f

/**
 * The lightness for the main color: the usual one, or, when so much color does not fit there, a
 * little nearer to where it does. Without this, past a point more saturation changed nothing.
 */
private fun roomFor(lightness: Float, chroma: Float, h: Float, dark: Boolean): Float {
    var l = lightness
    repeat(7) {
        val fits = oklchToLinear(l, chroma, h).all { it in -0.0005f..1.0005f }
        if (fits) return l
        l += if (dark) -0.02f else 0.015f
    }
    return l
}

/**
 * The color scheme for an accent. With [plain], only the buttons and marks have its color. [style]
 * is the same as on the PC: 0 tonal, 1 vibrant, 2 expressive, 3 neutral, 4 monochrome.
 */
internal fun accentScheme(accent: Int, dark: Boolean, plain: Boolean, style: Int = 0): ColorScheme {
    val (h, c0) = hueChroma(accent)
    val neutral = c0 < NEUTRAL_CHROMA || style == 4
    var gray = if (style == 4) 0f else (((accent shr 16) and 255) + ((accent shr 8) and 255) + (accent and 255)) / 765f
    // A gray is chosen as it looks on the light theme; on the dark one it is turned around.
    if (dark) gray = 1f - gray
    val c = if (neutral) {
        0f
    } else {
        when (style) {
            1 -> (c0 * 1.3f).coerceIn(0.14f, 0.24f)
            2 -> (c0 * 1.15f).coerceIn(0.12f, 0.21f)
            3 -> (c0 * 0.3f).coerceIn(0.02f, 0.045f)
            else -> c0.coerceIn(0.03f, 0.22f)
        }
    }
    // Expressive: the soft fills lean to the next hue and the surfaces are warmer and more tinted.
    val softHue = if (style == 2) (h + if (dark) 30f else 50f) % 360f else h
    val surfaceHue = if (style == 2) (h + 12f) % 360f else h
    val tint = when (style) {
        1 -> 2.4f
        2 -> 4.4f
        3 -> 0.5f
        else -> 1f
    }
    fun t(l: Float, k: Float) = oklch(l, c * k, h)
    fun n(l: Float, chroma: Float) = oklch(l, if (neutral || plain) 0f else chroma * tint, surfaceHue)
    val softBoost = when (style) {
        1 -> 1.4f
        2 -> if (dark) 1.7f else 2.4f
        else -> 1f
    }
    fun soft(l: Float, k: Float) = if (plain || neutral) oklch(l, 0f, softHue) else oklch(l, c * k * softBoost, softHue)
    // The brightness the person picked moves the main color a little up or down; the logo's purple
    // and the presets are the middle.
    val shift = if (neutral || accent == io.github.andrewmbx.materialmic.settings.AppearanceState.DEFAULT_ACCENT) {
        0f
    } else {
        ((lightnessOf(accent) - 0.6f) * 0.5f).coerceIn(-0.10f, 0.10f)
    }
    val primaryL = when {
        !neutral && dark -> roomFor(0.80f + shift, c, h, true)
        !neutral -> roomFor(0.50f + shift, c, h, false)
        dark -> 0.58f + 0.39f * gray
        else -> 0.18f + 0.40f * gray
    }
    fun onMain(normal: Color) = if (neutral) oklch(if (primaryL > 0.62f) 0.20f else 0.99f, 0f, h) else normal
    val tertiaryHue = (h + 60f) % 360f
    fun u(l: Float, k: Float) = oklch(l, c * k, tertiaryHue)

    return if (dark) {
        darkColorScheme(
            primary = t(primaryL, 1f),
            onPrimary = onMain(t(0.27f, 0.8f)),
            primaryContainer = t(0.38f, 0.8f),
            onPrimaryContainer = t(0.92f, 0.4f),
            inversePrimary = t(0.50f, 1f),
            secondary = soft(0.80f, 0.5f),
            onSecondary = soft(0.27f, 0.4f),
            secondaryContainer = soft(0.36f, 0.25f),
            onSecondaryContainer = soft(0.90f, 0.2f),
            tertiary = if (plain || neutral) t(0.80f, 0.5f) else u(0.80f, 0.6f),
            onTertiary = if (plain || neutral) t(0.27f, 0.4f) else u(0.27f, 0.5f),
            tertiaryContainer = if (plain || neutral) t(0.36f, 0.25f) else u(0.36f, 0.4f),
            onTertiaryContainer = if (plain || neutral) t(0.90f, 0.2f) else u(0.90f, 0.2f),
            background = n(0.19f, 0.012f),
            onBackground = n(0.92f, 0.01f),
            surface = n(0.19f, 0.012f),
            onSurface = n(0.92f, 0.01f),
            surfaceVariant = n(0.285f, 0.017f),
            onSurfaceVariant = n(0.78f, 0.015f),
            surfaceTint = t(primaryL, 1f),
            inverseSurface = n(0.92f, 0.01f),
            inverseOnSurface = n(0.22f, 0.012f),
            error = oklch(0.78f, 0.13f, 25f),
            onError = oklch(0.28f, 0.10f, 25f),
            errorContainer = oklch(0.36f, 0.10f, 25f),
            onErrorContainer = oklch(0.92f, 0.04f, 25f),
            outline = n(0.62f, 0.02f),
            outlineVariant = n(0.40f, 0.02f),
            scrim = Color.Black,
            surfaceBright = n(0.30f, 0.017f),
            surfaceDim = n(0.17f, 0.012f),
            surfaceContainerLowest = n(0.16f, 0.010f),
            surfaceContainerLow = n(0.21f, 0.013f),
            surfaceContainer = n(0.235f, 0.015f),
            surfaceContainerHigh = n(0.265f, 0.016f),
            surfaceContainerHighest = n(0.30f, 0.017f),
        )
    } else {
        lightColorScheme(
            primary = t(primaryL, 1f),
            onPrimary = onMain(n(0.99f, 0.005f)),
            primaryContainer = t(0.90f, 0.55f),
            onPrimaryContainer = t(0.28f, 0.9f),
            inversePrimary = t(0.80f, 1f),
            secondary = soft(0.45f, 0.5f),
            onSecondary = n(0.99f, 0.005f),
            secondaryContainer = soft(0.91f, 0.22f),
            onSecondaryContainer = soft(0.30f, 0.3f),
            tertiary = if (plain || neutral) t(0.45f, 0.5f) else u(0.45f, 0.6f),
            onTertiary = n(0.99f, 0.005f),
            tertiaryContainer = if (plain || neutral) t(0.91f, 0.25f) else u(0.91f, 0.35f),
            onTertiaryContainer = if (plain || neutral) t(0.30f, 0.3f) else u(0.30f, 0.5f),
            background = n(0.985f, 0.006f),
            onBackground = n(0.22f, 0.02f),
            surface = n(0.985f, 0.006f),
            onSurface = n(0.22f, 0.02f),
            surfaceVariant = n(0.92f, 0.015f),
            onSurfaceVariant = n(0.43f, 0.02f),
            surfaceTint = t(primaryL, 1f),
            inverseSurface = n(0.30f, 0.02f),
            inverseOnSurface = n(0.96f, 0.01f),
            error = oklch(0.52f, 0.19f, 27f),
            onError = oklch(0.99f, 0.01f, 27f),
            errorContainer = oklch(0.91f, 0.06f, 25f),
            onErrorContainer = oklch(0.30f, 0.10f, 25f),
            outline = n(0.58f, 0.02f),
            outlineVariant = n(0.82f, 0.02f),
            scrim = Color.Black,
            surfaceBright = n(0.99f, 0.005f),
            surfaceDim = n(0.90f, 0.015f),
            surfaceContainerLowest = n(1.0f, 0.0f),
            surfaceContainerLow = n(0.97f, 0.01f),
            surfaceContainer = n(0.95f, 0.012f),
            surfaceContainerHigh = n(0.93f, 0.014f),
            surfaceContainerHighest = n(0.91f, 0.015f),
        )
    }
}
