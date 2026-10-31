package io.github.andrewmbx.materialmic.audio

import androidx.annotation.StringRes
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update

data class CaptureState(
    val running: Boolean = false,
    /** Input levels from 0 to 1, for the level meters. Mono shows the same on both. */
    val levelL: Float = 0f,
    val levelR: Float = 0f,
    val stereo: Boolean = false,
    /** The phone was asked for stereo but sent the same sound on both sides. */
    val stereoIdentical: Boolean = false,
    /** The phone refused stereo, so the capture runs in mono. */
    val stereoRefused: Boolean = false,
    val echoActive: Boolean = false,
    val gainActive: Boolean = false,
    @StringRes val errorRes: Int? = null,
)

/** Shared state between the capture service and the UI. */
object CaptureStatus {
    private val _state = MutableStateFlow(CaptureState())
    val state: StateFlow<CaptureState> = _state.asStateFlow()

    fun update(transform: (CaptureState) -> CaptureState) {
        _state.update(transform)
    }
}
