package io.github.andrewmbx.materialmic.ui

import android.app.Application
import android.media.AudioDeviceCallback
import android.media.AudioDeviceInfo
import android.media.AudioManager
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.AndroidViewModel
import io.github.andrewmbx.materialmic.audio.AudioInputs
import io.github.andrewmbx.materialmic.audio.InputDevice
import io.github.andrewmbx.materialmic.audio.LiveControls
import io.github.andrewmbx.materialmic.audio.MicSettings
import io.github.andrewmbx.materialmic.settings.SettingsStore

class MicViewModel(application: Application) : AndroidViewModel(application) {

    private val store = SettingsStore(application)
    private val audioManager = application.getSystemService(AudioManager::class.java)

    var settings by mutableStateOf(store.load())
        private set

    var volume by mutableFloatStateOf(store.loadVolume())
        private set

    var devices by mutableStateOf(emptyList<InputDevice>())
        private set

    var builtInMicCount by mutableIntStateOf(0)
        private set

    private val deviceCallback = object : AudioDeviceCallback() {
        override fun onAudioDevicesAdded(addedDevices: Array<out AudioDeviceInfo>?) = refreshDevices()
        override fun onAudioDevicesRemoved(removedDevices: Array<out AudioDeviceInfo>?) = refreshDevices()
    }

    init {
        LiveControls.setVolume(volume)
        refreshDevices()
        audioManager.registerAudioDeviceCallback(deviceCallback, null)
    }

    fun update(transform: (MicSettings) -> MicSettings) {
        settings = transform(settings)
        store.save(settings)
    }

    fun changeVolume(value: Float) {
        volume = value
        LiveControls.setVolume(value)
    }

    fun saveVolume() = store.saveVolume(volume)

    private fun refreshDevices() {
        val app = getApplication<Application>()
        devices = AudioInputs.list(app)
        builtInMicCount = AudioInputs.builtInMicCount(app)
    }

    override fun onCleared() {
        audioManager.unregisterAudioDeviceCallback(deviceCallback)
    }
}
