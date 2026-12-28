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
import io.github.andrewmbx.materialmic.net.PairFail
import io.github.andrewmbx.materialmic.net.PairedPc
import io.github.andrewmbx.materialmic.net.PairingClient
import io.github.andrewmbx.materialmic.net.PairingException
import io.github.andrewmbx.materialmic.net.PairingStore
import io.github.andrewmbx.materialmic.net.QrOffer
import io.github.andrewmbx.materialmic.net.WakeListener
import io.github.andrewmbx.materialmic.settings.SettingsHub
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.StateFlow
import io.github.andrewmbx.materialmic.net.BtLink
import io.github.andrewmbx.materialmic.net.LinkVia
import io.github.andrewmbx.materialmic.net.UsbTether
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.stateIn
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeoutOrNull

/** What the pairing dialog shows. */
sealed interface PairingUi {
    data object Idle : PairingUi

    /** Waiting for the PC (its person has to say yes there). */
    data class Connecting(val pcName: String) : PairingUi

    /** A PC that was picked on the PC itself asks to pair: this phone's person says yes or no. */
    data class Invite(val pcName: String) : PairingUi

    data class Failed(val pcName: String, val reason: PairFail = PairFail.OTHER) : PairingUi
}

class MicViewModel(application: Application) : AndroidViewModel(application) {

    private companion object {
        const val DIRECT_SEARCH_MS = 4_000L
    }

    private val audioManager = application.getSystemService(AudioManager::class.java)
    private val pairingStore = PairingStore(application)
    private val discovery = Discovery(application)
    private var inviteAnswer: CompletableDeferred<Boolean>? = null

    val settings: StateFlow<MicSettings> = SettingsHub.settings
    /** PCs on a USB tether or bonded over Bluetooth, which the network search does not see. */
    private val direct = MutableStateFlow<Map<String, FoundPc>>(emptyMap())
    private var directSearch: Job? = null
    val nearby: StateFlow<Map<String, FoundPc>> =
        combine(discovery.found, direct) { network, other -> network + other }
            .stateIn(viewModelScope, SharingStarted.Eagerly, emptyMap())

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

    /** The PCs screen is searching the network by itself. */
    @Volatile
    private var screenSearching = false

    fun startDiscovery() {
        screenSearching = true
        discovery.start()
        directSearch?.cancel()
        directSearch = viewModelScope.launch(Dispatchers.IO) {
            // Only while such a screen is open.
            while (true) {
                direct.value = findDirect()
                delay(DIRECT_SEARCH_MS)
            }
        }
    }

    private fun findDirect(): Map<String, FoundPc> {
        val found = LinkedHashMap<String, FoundPc>()
        if (settings.value.bluetooth) {
            val paired = pairingStore.pcs()
            val known = paired.mapNotNull { pairingStore.lastBluetooth(it.id) }.toSet()
            val names = paired.map { it.name }.toSet()
            for (device in BtLink.candidates(getApplication<Application>(), null)) {
                val name = try {
                    device.name
                } catch (e: SecurityException) {
                    null
                } ?: continue
                if (device.address !in known && name !in names) {
                    found["bt:${device.address}"] = FoundPc("bt:${device.address}", name, device.address, 0, LinkVia.BLUETOOTH)
                }
            }
        }
        UsbTether.find().forEach { found[it.id] = it }
        return found
    }

    fun stopDiscovery() {
        screenSearching = false
        discovery.stop()
        directSearch?.cancel()
        directSearch = null
        direct.value = emptyMap()
    }

    /** Pairs with a PC found on the network. The person says yes on the PC. */
    fun pairWith(pc: FoundPc) {
        if (pairing != PairingUi.Idle) return
        launchPairing(pc.name) {
            if (pc.via == LinkVia.BLUETOOTH) {
                PairingClient.pairNearbyBluetooth(getApplication<Application>(), pc.host, pairingStore)
            } else {
                PairingClient.pair(pc.host, pc.port, pairingStore)
            }
        }
    }

    /** Pairs with the PC whose code was scanned (the link the camera opened). */
    fun pairWithLink(link: String?) {
        val offer = QrOffer.parse(link) ?: return
        if (pairing != PairingUi.Idle) return
        launchPairing(offer.name.ifBlank { "PC" }) { PairingClient.pairQr(offer, pairingStore, getApplication<Application>(), settings.value.bluetooth) }
    }

    private fun launchPairing(pcName: String, work: () -> Unit) {
        pairing = PairingUi.Connecting(pcName)
        viewModelScope.launch(Dispatchers.IO) {
            pairing = try {
                work()
                refreshPcs()
                PairingUi.Idle
            } catch (e: PairingException) {
                PairingUi.Failed(pcName, e.reason)
            } catch (e: Exception) {
                PairingUi.Failed(pcName)
            }
        }
    }

    /**
     * The app is open (or not): this phone says so on the network, so a PC can list it by name and
     * invite it to pair, wherever the person is in the app, and the invitation is asked about here.
     */
    fun setAddingPc(open: Boolean) {
        WakeListener.inviteHandler = if (open) ::onInvite else null
        WakeListener.setPairing(open)
    }

    /** Runs on the listener's thread: asks the person and, on yes, pairs with the PC that asked. */
    private fun onInvite(invite: WakeListener.PcInvite): Boolean {
        // Only a PC this phone also sees on the network, at the address the invitation came from. When
        // the PCs screen is not the one open, the search for it starts now and gets a few seconds.
        val searchNow = !screenSearching
        if (searchNow) discovery.start()
        var seen = nearby.value[invite.id]
        var waited = 0
        while (seen == null && waited < 15) {
            Thread.sleep(200)
            waited++
            seen = nearby.value[invite.id]
        }
        if (searchNow && !screenSearching) discovery.stop()
        if (seen == null || seen.host != invite.host || pairing != PairingUi.Idle) return false
        val answer = CompletableDeferred<Boolean>()
        inviteAnswer = answer
        pairing = PairingUi.Invite(invite.name)
        val allowed = try {
            runBlocking { withTimeoutOrNull(75_000) { answer.await() } } == true
        } finally {
            inviteAnswer = null
        }
        if (allowed) {
            launchPairing(invite.name) { PairingClient.pair(invite.host, invite.port, pairingStore) }
        } else if (pairing is PairingUi.Invite) {
            pairing = PairingUi.Idle
        }
        return allowed
    }

    /** The person says whether this phone may pair with the PC that invited it. */
    fun answerInvite(allow: Boolean) {
        inviteAnswer?.complete(allow)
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
        setAddingPc(false)
        audioManager.unregisterAudioDeviceCallback(deviceCallback)
        discovery.stop()
    }
}
