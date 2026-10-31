package io.github.andrewmbx.materialmic.audio

import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update

data class LiveState(
    val muted: Boolean = false,
    /** Volume multiplier: 1.0 is unchanged, 2.0 is twice as loud. */
    val volume: Float = 1f,
)

/** Controls that change the sound right away, without restarting the capture. */
object LiveControls {
    const val MAX_VOLUME = 2f

    private val _state = MutableStateFlow(LiveState())
    val state: StateFlow<LiveState> = _state.asStateFlow()

    fun setMuted(muted: Boolean) = _state.update { it.copy(muted = muted) }

    fun setVolume(volume: Float) = _state.update { it.copy(volume = volume.coerceIn(0f, MAX_VOLUME)) }
}
