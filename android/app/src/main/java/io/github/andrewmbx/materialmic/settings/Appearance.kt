package io.github.andrewmbx.materialmic.settings

import android.content.Context
import android.content.SharedPreferences
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow

/**
 * How the app looks. [theme]: 0 follows the phone, 1 is light, 2 is dark. [accent] is the color
 * the person chose (as 0xFFRRGGBB), or [SYSTEM] to take the colors the phone makes from the
 * wallpaper. [plain]: only the buttons and other marks have the color; the rest is gray.
 * [haptics]: the vibrations that go with touches and animations.
 */
data class AppearanceState(
    val theme: Int = 0,
    val accent: Int = DEFAULT_ACCENT,
    val plain: Boolean = false,
    val haptics: Boolean = true,
) {
    companion object {
        /** Take the phone's own colors (Android 12 and later). */
        const val SYSTEM = 0

        /** The logo's purple, the same as on the PC. */
        const val DEFAULT_ACCENT = 0xFF6750A4.toInt()
    }
}

/** Holds the look of the app and keeps it between runs. */
object Appearance {
    private var prefs: SharedPreferences? = null
    private val _state = MutableStateFlow(AppearanceState())
    val state: StateFlow<AppearanceState> = _state.asStateFlow()

    @Synchronized
    fun init(context: Context) {
        if (prefs != null) return
        val p = context.getSharedPreferences("appearance", Context.MODE_PRIVATE)
        prefs = p
        _state.value = AppearanceState(
            theme = p.getInt("theme", 0).coerceIn(0, 2),
            accent = p.getInt("accent", AppearanceState.DEFAULT_ACCENT),
            plain = p.getBoolean("plain", false),
            haptics = p.getBoolean("haptics", true),
        )
    }

    @Synchronized
    fun update(transform: (AppearanceState) -> AppearanceState) {
        val next = transform(_state.value)
        _state.value = next
        prefs?.edit()
            ?.putInt("theme", next.theme)
            ?.putInt("accent", next.accent)
            ?.putBoolean("plain", next.plain)
            ?.putBoolean("haptics", next.haptics)
            ?.apply()
    }
}
