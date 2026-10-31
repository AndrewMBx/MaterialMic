package io.github.andrewmbx.materialmic.audio

import android.media.MediaRecorder

/** Which Android audio source the capture uses. Different sources can pick different microphones. */
enum class SourceOption(val androidSource: Int) {
    MIC(MediaRecorder.AudioSource.MIC),
    VOICE_RECOGNITION(MediaRecorder.AudioSource.VOICE_RECOGNITION),
    CAMCORDER(MediaRecorder.AudioSource.CAMCORDER),
    UNPROCESSED(MediaRecorder.AudioSource.UNPROCESSED),
}

/** Preferred microphone direction. Only some phones honor this. */
enum class DirectionOption { AUTO, FRONT, BACK }

data class MicSettings(
    /** Id of the chosen input device, or null for automatic. */
    val deviceId: Int? = null,
    val source: SourceOption = SourceOption.MIC,
    val direction: DirectionOption = DirectionOption.AUTO,
    val echoCancellation: Boolean = true,
    val noiseSuppression: Boolean = true,
    val autoGain: Boolean = false,
)
