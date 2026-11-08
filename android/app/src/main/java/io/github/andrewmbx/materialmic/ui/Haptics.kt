package io.github.andrewmbx.materialmic.ui

import android.content.Context
import android.os.Build
import android.os.VibrationEffect
import android.os.Vibrator
import android.os.VibratorManager
import android.provider.Settings
import io.github.andrewmbx.materialmic.settings.Appearance

/**
 * The touch feedback of the app. Each feeling is made of the phone's own primitives (a click, a
 * thud, a tick, a rise, a fall) and is paired with something that moves on the screen:
 *
 *  - [tick]     a light mark: moving over a choice, a step of a slider, a tab
 *  - [click]    a firm press: a button, an option
 *  - [on] / [off]  a switch: a step up with a click, a soft step down
 *  - [connect]  the orb landing: a rise, then a thud when it touches (as the spring does)
 *  - [disconnect] the orb letting go: a fall, then a faint tick
 *  - [limit]    the end of a slider
 *
 * It does nothing when the person turned it off here or in the phone's settings. A phone that lacks
 * a primitive gets the closest ready-made effect instead.
 */
object Haptics {
    private var vibrator: Vibrator? = null
    private var resolver: android.content.ContentResolver? = null
    private var support = 0

    private const val P_CLICK = 1 shl 0
    private const val P_THUD = 1 shl 1
    private const val P_TICK = 1 shl 2
    private const val P_RISE = 1 shl 3
    private const val P_FALL = 1 shl 4
    private const val P_LOW = 1 shl 5

    fun init(context: Context) {
        val app = context.applicationContext
        resolver = app.contentResolver
        val v = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            app.getSystemService(VibratorManager::class.java)?.defaultVibrator
        } else {
            @Suppress("DEPRECATION") app.getSystemService(Context.VIBRATOR_SERVICE) as? Vibrator
        }
        vibrator = v
        if (v == null || !v.hasVibrator()) return
        fun has(id: Int) = v.areAllPrimitivesSupported(id)
        var s = 0
        if (has(VibrationEffect.Composition.PRIMITIVE_CLICK)) s = s or P_CLICK
        if (has(VibrationEffect.Composition.PRIMITIVE_THUD)) s = s or P_THUD
        if (has(VibrationEffect.Composition.PRIMITIVE_TICK)) s = s or P_TICK
        if (has(VibrationEffect.Composition.PRIMITIVE_QUICK_RISE)) s = s or P_RISE
        if (has(VibrationEffect.Composition.PRIMITIVE_QUICK_FALL)) s = s or P_FALL
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S && has(VibrationEffect.Composition.PRIMITIVE_LOW_TICK)) s = s or P_LOW
        support = s
    }

    private fun allowed(): Boolean {
        val v = vibrator ?: return false
        if (!v.hasVibrator()) return false
        if (!Appearance.state.value.haptics) return false
        val r = resolver ?: return true
        return Settings.System.getInt(r, Settings.System.HAPTIC_FEEDBACK_ENABLED, 1) != 0
    }

    private class Beat(val primitive: Int, val strength: Float, val delayMs: Int)

    /** Plays [beats] as a composition, or [fallback] when a primitive is missing. */
    private fun play(need: Int, beats: List<Beat>, fallback: () -> VibrationEffect?) {
        val v = vibrator ?: return
        val effect = if (support and need == need) {
            runCatching {
                val c = VibrationEffect.startComposition()
                beats.forEach { c.addPrimitive(it.primitive, it.strength, it.delayMs) }
                c.compose()
            }.getOrNull()
        } else {
            null
        } ?: fallback()
        if (effect != null) runCatching { v.vibrate(effect) }
    }

    private fun predefined(id: Int) = { VibrationEffect.createPredefined(id) }

    private fun low(strength: Float) =
        if (support and P_LOW != 0) Beat(VibrationEffect.Composition.PRIMITIVE_LOW_TICK, strength, 0)
        else Beat(VibrationEffect.Composition.PRIMITIVE_TICK, strength * 0.7f, 0)

    /** A light mark. */
    fun tick(strength: Float = 0.6f) {
        if (!allowed()) return
        play(P_TICK, listOf(Beat(VibrationEffect.Composition.PRIMITIVE_TICK, strength, 0)), predefined(VibrationEffect.EFFECT_TICK))
    }

    /** A firm press. */
    fun click(strength: Float = 0.8f) {
        if (!allowed()) return
        play(P_CLICK, listOf(Beat(VibrationEffect.Composition.PRIMITIVE_CLICK, strength, 0)), predefined(VibrationEffect.EFFECT_CLICK))
    }

    /** A switch turned on: a short rise that ends in a click. */
    fun on() {
        if (!allowed()) return
        play(
            P_RISE or P_CLICK,
            listOf(
                Beat(VibrationEffect.Composition.PRIMITIVE_QUICK_RISE, 0.35f, 0),
                Beat(VibrationEffect.Composition.PRIMITIVE_CLICK, 0.75f, 12),
            ),
            predefined(VibrationEffect.EFFECT_CLICK),
        )
    }

    /** A switch turned off: a soft fall. */
    fun off() {
        if (!allowed()) return
        play(
            P_FALL or P_TICK,
            listOf(
                Beat(VibrationEffect.Composition.PRIMITIVE_QUICK_FALL, 0.3f, 0),
                Beat(VibrationEffect.Composition.PRIMITIVE_TICK, 0.35f, 8),
            ),
            predefined(VibrationEffect.EFFECT_TICK),
        )
    }

    fun toggle(value: Boolean) = if (value) on() else off()

    /** The orb connecting: it rises and lands when the spring first touches (about 110 ms in). */
    fun connect() {
        if (!allowed()) return
        play(
            P_RISE or P_THUD,
            listOf(
                Beat(VibrationEffect.Composition.PRIMITIVE_QUICK_RISE, 0.6f, 0),
                Beat(VibrationEffect.Composition.PRIMITIVE_THUD, 0.9f, 70),
            ),
        ) { VibrationEffect.createWaveform(longArrayOf(0, 18, 70, 28), intArrayOf(0, 120, 0, 255), -1) }
    }

    /** The orb letting go. */
    fun disconnect() {
        if (!allowed()) return
        play(
            P_FALL or P_TICK,
            listOf(
                Beat(VibrationEffect.Composition.PRIMITIVE_QUICK_FALL, 0.7f, 0),
                Beat(VibrationEffect.Composition.PRIMITIVE_TICK, 0.4f, 55),
            ),
        ) { VibrationEffect.createWaveform(longArrayOf(0, 22, 55, 10), intArrayOf(0, 140, 0, 70), -1) }
    }

    /** The end of a slider: a thud. */
    fun limit() {
        if (!allowed()) return
        play(P_THUD, listOf(Beat(VibrationEffect.Composition.PRIMITIVE_THUD, 0.7f, 0)), predefined(VibrationEffect.EFFECT_HEAVY_CLICK))
    }

    /** One step of a slider; a bit stronger on the steps that count (every [every]th). */
    fun step(index: Int, every: Int = 5) {
        if (index % every == 0) tick(0.75f) else {
            if (!allowed()) return
            val b = low(0.5f)
            play(if (support and P_LOW != 0) P_LOW else P_TICK, listOf(b), predefined(VibrationEffect.EFFECT_TICK))
        }
    }
}
