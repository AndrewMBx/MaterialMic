package io.github.andrewmbx.materialmic.audio

import android.content.Context
import android.media.AudioDeviceInfo
import android.media.AudioManager
import android.media.MicrophoneInfo
import io.github.andrewmbx.materialmic.R

data class InputDevice(
    val id: Int,
    val label: String,
    val builtIn: Boolean,
)

object AudioInputs {

    private val SUPPORTED_TYPES = setOf(
        AudioDeviceInfo.TYPE_BUILTIN_MIC,
        AudioDeviceInfo.TYPE_WIRED_HEADSET,
        AudioDeviceInfo.TYPE_USB_DEVICE,
        AudioDeviceInfo.TYPE_USB_HEADSET,
    )

    /** Input devices the user can pick from. */
    fun list(context: Context): List<InputDevice> {
        val manager = context.getSystemService(AudioManager::class.java)
        return manager.getDevices(AudioManager.GET_DEVICES_INPUTS)
            .filter { it.type in SUPPORTED_TYPES }
            .map { info ->
                InputDevice(
                    id = info.id,
                    label = labelFor(context, info),
                    builtIn = info.type == AudioDeviceInfo.TYPE_BUILTIN_MIC,
                )
            }
    }

    /**
     * The device that will actually be used: the one the user chose if it is still
     * connected, otherwise an external microphone if present, otherwise the built-in one.
     */
    fun resolve(devices: List<InputDevice>, settings: MicSettings): InputDevice? =
        settings.deviceId?.let { id -> devices.firstOrNull { it.id == id } }
            ?: devices.firstOrNull { !it.builtIn }
            ?: devices.firstOrNull { it.builtIn }

    /** How many microphones are built into the phone body (0 if the phone does not say). */
    fun builtInMicCount(context: Context): Int = try {
        context.getSystemService(AudioManager::class.java)
            .microphones
            .count { it.location != MicrophoneInfo.LOCATION_PERIPHERAL }
    } catch (e: Exception) {
        0
    }

    private fun labelFor(context: Context, info: AudioDeviceInfo): String = when (info.type) {
        AudioDeviceInfo.TYPE_BUILTIN_MIC -> context.getString(R.string.input_builtin)
        AudioDeviceInfo.TYPE_WIRED_HEADSET -> context.getString(R.string.input_wired)
        else -> {
            val name = info.productName?.toString().orEmpty()
            name.ifBlank { context.getString(R.string.input_usb) }
        }
    }
}
