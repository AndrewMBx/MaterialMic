package io.github.andrewmbx.materialmic.audio

import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update

data class LiveState(
    val muted: Boolean = false,
    /**
     * Volume multiplier: 1.0 is unchanged, 3.0 is three times as loud. The phone only lowers the
     * sound; the PC raises it above 1.0 (with a limiter, so it does not distort harshly).
     */
    val volume: Float = 1f,
)

/** Controls that change the sound right away, without restarting the capture. */
object LiveControls {
    const val MAX_VOLUME = 3f

    private val _state = MutableStateFlow(LiveState())
    val state: StateFlow<LiveState> = _state.asStateFlow()

    fun setMuted(muted: Boolean) = _state.update { it.copy(muted = muted) }

    fun setVolume(volume: Float) = _state.update { it.copy(volume = volume.coerceIn(0f, MAX_VOLUME)) }
}
