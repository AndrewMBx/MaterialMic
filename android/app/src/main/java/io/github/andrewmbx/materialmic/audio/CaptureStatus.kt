package io.github.andrewmbx.materialmic.audio

import androidx.annotation.StringRes
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update

data class CaptureState(
    val running: Boolean = false,
    /** Input level from 0 to 1, for the level meter. */
    val level: Float = 0f,
    val echoActive: Boolean = false,
    val noiseActive: Boolean = false,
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
