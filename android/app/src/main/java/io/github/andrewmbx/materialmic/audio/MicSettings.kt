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
    /** Opus bitrate in kbps for the whole stream; 0 = automatic (32 kbps per channel). */
    val bitrateKbps: Int = 0,
    /** Stay ready in the background so the PC can ask the phone to connect. */
    val ready: Boolean = false,
    /** How long "ready" stays on once switched on, in minutes. 0 = until the person turns it off. */
    val readyMinutes: Int = 0,
    /** When "ready" turns itself off (epoch millis), or 0 if it has no end. */
    val readyUntil: Long = 0L,
    /** The notice of "ready" is as quiet as Android allows: down in the silent section, no icon in the status bar. */
    val quietWaiting: Boolean = false,
    /** Also look for the PC over Bluetooth, when USB and Wi-Fi do not find it. */
    val bluetooth: Boolean = false,
) {
    /**
     * True if changing from [old] to this needs the capture to start over. Turning noise
     * suppression on or off does not: the PC does that work.
     */
    fun needsRestartFrom(old: MicSettings): Boolean =
        copy(
            noiseSuppression = old.noiseSuppression,
            ready = old.ready,
            readyMinutes = old.readyMinutes,
            readyUntil = old.readyUntil,
            quietWaiting = old.quietWaiting,
            bluetooth = old.bluetooth,
        ) != old

    /** This setting with "ready" turned on or off, starting the time limit now. */
    fun withReady(on: Boolean, now: Long = System.currentTimeMillis()): MicSettings = copy(
        ready = on,
        readyUntil = if (on && readyMinutes > 0) now + readyMinutes * 60_000L else 0L,
    )

    /** "Ready" has run out of time. */
    fun readyExpired(now: Long = System.currentTimeMillis()): Boolean = ready && readyUntil in 1..now
}
