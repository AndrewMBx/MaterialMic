package io.github.andrewmbx.materialmic.ui

import android.app.Application
import android.media.AudioDeviceCallback
import android.media.AudioDeviceInfo
import android.media.AudioManager
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import io.github.andrewmbx.materialmic.audio.AudioInputs
import io.github.andrewmbx.materialmic.audio.InputDevice
import io.github.andrewmbx.materialmic.audio.MicSettings
import io.github.andrewmbx.materialmic.net.Discovery
import io.github.andrewmbx.materialmic.net.FoundPc
import io.github.andrewmbx.materialmic.net.PairedPc
import io.github.andrewmbx.materialmic.net.PairingClient
import io.github.andrewmbx.materialmic.net.PairingStore
import io.github.andrewmbx.materialmic.settings.SettingsHub
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking

/** What the pairing dialog shows. */
sealed interface PairingUi {
    data object Idle : PairingUi
    data class Connecting(val pcName: String) : PairingUi
    data class Confirm(val pcName: String, val code: String) : PairingUi
    data class Failed(val pcName: String) : PairingUi
}

class MicViewModel(application: Application) : AndroidViewModel(application) {

    private val audioManager = application.getSystemService(AudioManager::class.java)
    private val pairingStore = PairingStore(application)
    private val discovery = Discovery(application)
    private var pendingAnswer: CompletableDeferred<Boolean>? = null

    val settings: StateFlow<MicSettings> = SettingsHub.settings
    val nearby: StateFlow<Map<String, FoundPc>> = discovery.found

    var devices by mutableStateOf(emptyList<InputDevice>())
        private set

    var builtInMicCount by mutableIntStateOf(0)
        private set

    var pcs by mutableStateOf(pairingStore.pcs())
        private set

    var selectedPcId by mutableStateOf(pairingStore.selected()?.id)
        private set

    var phoneName by mutableStateOf(pairingStore.phoneName)
        private set

    var pairing by mutableStateOf<PairingUi>(PairingUi.Idle)
        private set

    private val deviceCallback = object : AudioDeviceCallback() {
        override fun onAudioDevicesAdded(addedDevices: Array<out AudioDeviceInfo>?) = refreshDevices()
        override fun onAudioDevicesRemoved(removedDevices: Array<out AudioDeviceInfo>?) = refreshDevices()
    }

    init {
        refreshDevices()
        audioManager.registerAudioDeviceCallback(deviceCallback, null)
    }

    fun update(transform: (MicSettings) -> MicSettings) = SettingsHub.update(transform)

    fun startDiscovery() = discovery.start()

    fun stopDiscovery() = discovery.stop()

    fun pairWith(pc: FoundPc) {
        if (pairing != PairingUi.Idle) return
        pairing = PairingUi.Connecting(pc.name)
        viewModelScope.launch(Dispatchers.IO) {
            try {
                PairingClient.pair(pc.host, pc.port, pairingStore) { name, code ->
                    val answer = CompletableDeferred<Boolean>()
                    pendingAnswer = answer
                    pairing = PairingUi.Confirm(name, code)
                    runBlocking { answer.await() }
                }
                refreshPcs()
                pairing = PairingUi.Idle
            } catch (e: Exception) {
                pairing = PairingUi.Failed(pc.name)
            } finally {
                pendingAnswer = null
            }
        }
    }

    /** The person says whether the code on the phone matches the one on the PC. */
    fun answerPairing(matches: Boolean) {
        pendingAnswer?.complete(matches)
        if (!matches) pairing = PairingUi.Idle
    }

    fun dismissPairing() {
        pairing = PairingUi.Idle
    }

    fun selectPc(id: String) {
        pairingStore.select(id)
        refreshPcs()
    }

    fun forgetPc(id: String) {
        pairingStore.remove(id)
        refreshPcs()
    }

    fun renamePc(id: String, name: String) {
        pairingStore.rename(id, name)
        refreshPcs()
    }

    fun renamePhone(name: String) {
        pairingStore.setPhoneName(name)
        phoneName = pairingStore.phoneName
    }

    /** Reads the paired PCs again (a PC may have told us its new name while connecting). */
    fun refreshPcs() {
        pcs = pairingStore.pcs()
        selectedPcId = pairingStore.selected()?.id
        phoneName = pairingStore.phoneName
    }

    private fun refreshDevices() {
        val app = getApplication<Application>()
        devices = AudioInputs.list(app)
        builtInMicCount = AudioInputs.builtInMicCount(app)
    }

    override fun onCleared() {
        audioManager.unregisterAudioDeviceCallback(deviceCallback)
        discovery.stop()
    }
}
