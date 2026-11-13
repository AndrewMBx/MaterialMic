package io.github.andrewmbx.materialmic.settings

import android.content.Context
import io.github.andrewmbx.materialmic.audio.MicSettings
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow

/**
 * The one place that holds the microphone settings. The screen, the capture service and the
 * PC (through the link) all read and change them here, so they stay in sync.
 */
object SettingsHub {
    private lateinit var store: SettingsStore
    private val _settings = MutableStateFlow(MicSettings())
    val settings: StateFlow<MicSettings> = _settings.asStateFlow()

    @Synchronized
    fun init(context: Context) {
        if (::store.isInitialized) return
        store = SettingsStore(context)
        val loaded = store.load()
        // "Ready" that ran out of time while the app was closed stays off.
        _settings.value = if (loaded.readyExpired()) loaded.withReady(false).also { store.save(it) } else loaded
    }

    @Synchronized
    fun update(transform: (MicSettings) -> MicSettings) {
        val next = transform(_settings.value)
        _settings.value = next
        store.save(next)
    }

    fun loadVolume(): Float = store.loadVolume()

    fun saveVolume(volume: Float) = store.saveVolume(volume)

    fun onboarded(): Boolean = store.loadOnboarded()

    fun finishOnboarding() = store.saveOnboarded()
}
