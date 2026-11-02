package io.github.andrewmbx.materialmic.audio

import android.media.MediaRecorder

/** Which Android audio source the capture uses. Different sources can pick different microphones. */
enum class SourceOption(val androidSource: Int) {
    MIC(MediaRecorder.AudioSource.MIC),
    VOICE_RECOGNITION(MediaRecorder.AudioSource.VOICE_RECOGNITION),
    /** The phone's call processing: what makes echo cancellation and gain actually work. */
    VOICE_COMMUNICATION(MediaRecorder.AudioSource.VOICE_COMMUNICATION),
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
    /** Use both built-in microphones as left and right (experimental). */
    val stereo: Boolean = false,
    /** Send raw audio instead of Opus: less delay, more Wi-Fi. */
    val lowLatency: Boolean = false,
    /** Stay ready in the background so the PC can ask the phone to connect. */
    val ready: Boolean = false,
) {
    /**
     * True if changing from [old] to this needs the capture to start over. Turning noise
     * suppression on or off does not: the PC does that work.
     */
    fun needsRestartFrom(old: MicSettings): Boolean =
        copy(noiseSuppression = old.noiseSuppression, ready = old.ready) != old
}
