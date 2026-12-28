package io.github.andrewmbx.materialmic.settings

import android.content.Context
import io.github.andrewmbx.materialmic.audio.DirectionOption
import io.github.andrewmbx.materialmic.audio.MicSettings
import io.github.andrewmbx.materialmic.audio.SourceOption

/** Saves the microphone settings in SharedPreferences (no extra dependency needed). */
class SettingsStore(context: Context) {

    private val prefs = context.applicationContext.getSharedPreferences(FILE, Context.MODE_PRIVATE)

    fun load(): MicSettings = MicSettings(
        deviceId = if (prefs.contains(KEY_DEVICE)) prefs.getInt(KEY_DEVICE, 0) else null,
        source = prefs.getString(KEY_SOURCE, null).toEnumOrDefault(SourceOption.MIC),
        direction = prefs.getString(KEY_DIRECTION, null).toEnumOrDefault(DirectionOption.AUTO),
        echoCancellation = prefs.getBoolean(KEY_ECHO, true),
        noiseSuppression = prefs.getBoolean(KEY_NOISE, true),
        autoGain = prefs.getBoolean(KEY_GAIN, false),
        stereo = prefs.getBoolean(KEY_STEREO, false),
        lowLatency = prefs.getBoolean(KEY_LOW_LATENCY, false),
        bitrateKbps = prefs.getInt(KEY_BITRATE, 0),
        ready = prefs.getBoolean(KEY_READY, false),
        readyMinutes = prefs.getInt(KEY_READY_MINUTES, 0),
        readyUntil = prefs.getLong(KEY_READY_UNTIL, 0L),
        quietWaiting = prefs.getBoolean(KEY_QUIET_WAITING, false),
        bluetooth = prefs.getBoolean(KEY_BLUETOOTH, false),
    )

    fun save(settings: MicSettings) {
        val editor = prefs.edit()
        val deviceId = settings.deviceId
        if (deviceId == null) editor.remove(KEY_DEVICE) else editor.putInt(KEY_DEVICE, deviceId)
        editor.putString(KEY_SOURCE, settings.source.name)
        editor.putString(KEY_DIRECTION, settings.direction.name)
        editor.putBoolean(KEY_ECHO, settings.echoCancellation)
        editor.putBoolean(KEY_NOISE, settings.noiseSuppression)
        editor.putBoolean(KEY_GAIN, settings.autoGain)
        editor.putBoolean(KEY_STEREO, settings.stereo)
        editor.putBoolean(KEY_LOW_LATENCY, settings.lowLatency)
        editor.putInt(KEY_BITRATE, settings.bitrateKbps)
        editor.putBoolean(KEY_READY, settings.ready)
        editor.putInt(KEY_READY_MINUTES, settings.readyMinutes)
        editor.putLong(KEY_READY_UNTIL, settings.readyUntil)
        editor.putBoolean(KEY_QUIET_WAITING, settings.quietWaiting)
        editor.putBoolean(KEY_BLUETOOTH, settings.bluetooth)
        editor.apply()
    }

    fun loadVolume(): Float = prefs.getFloat(KEY_VOLUME, 1f)

    /** The audio treatment settings, as text (see `PcFx`); null if never saved. */
    fun loadFx(): String? = prefs.getString(KEY_FX, null)

    fun saveFx(text: String) {
        prefs.edit().putString(KEY_FX, text).apply()
    }

    /** A copy of the settings saved on the PC (names and values, as the PC sent them); null if none yet. */
    fun loadPresets(): String? = prefs.getString(KEY_PRESETS, null)

    fun savePresets(text: String) {
        prefs.edit().putString(KEY_PRESETS, text).apply()
    }

    /** Whether the first-run steps were shown (or skipped). */
    fun loadOnboarded(): Boolean = prefs.getBoolean(KEY_ONBOARDED, false)

    fun saveOnboarded() {
        prefs.edit().putBoolean(KEY_ONBOARDED, true).apply()
    }

    fun saveVolume(volume: Float) {
        prefs.edit().putFloat(KEY_VOLUME, volume).apply()
    }

    private inline fun <reified T : Enum<T>> String?.toEnumOrDefault(default: T): T =
        this?.let { name -> enumValues<T>().firstOrNull { it.name == name } } ?: default

    private companion object {
        const val FILE = "mic_settings"
        const val KEY_FX = "pc_fx"
        const val KEY_PRESETS = "pc_presets"
        const val KEY_ONBOARDED = "onboarded"
        const val KEY_DEVICE = "device_id"
        const val KEY_SOURCE = "source"
        const val KEY_DIRECTION = "direction"
        const val KEY_ECHO = "echo_cancellation"
        const val KEY_NOISE = "noise_suppression"
        const val KEY_GAIN = "auto_gain"
        const val KEY_VOLUME = "volume"
        const val KEY_STEREO = "stereo"
        const val KEY_LOW_LATENCY = "low_latency"
        const val KEY_BITRATE = "bitrate_kbps"
        const val KEY_READY = "ready"
        // New key: the old default (4 hours) turned "ready" off by itself, which surprised people.
        const val KEY_READY_MINUTES = "ready_minutes_v2"
        const val KEY_READY_UNTIL = "ready_until"
        const val KEY_QUIET_WAITING = "quiet_waiting"
        const val KEY_BLUETOOTH = "bluetooth"
    }
}
