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
        val infos = manager.getDevices(AudioManager.GET_DEVICES_INPUTS)
            .filter { it.type in SUPPORTED_TYPES }
        val builtInCount = infos.count { it.type == AudioDeviceInfo.TYPE_BUILTIN_MIC }
        var builtInIndex = 0
        return infos.map { info ->
            val isBuiltIn = info.type == AudioDeviceInfo.TYPE_BUILTIN_MIC
            InputDevice(
                id = info.id,
                label = if (isBuiltIn) {
                    builtInLabel(context, info, builtInCount, ++builtInIndex)
                } else {
                    labelFor(context, info)
                },
                builtIn = isBuiltIn,
            )
        }
    }

    /**
     * Phones with several built-in microphones list them all as "built-in microphone". The
     * address often says where each one is ("bottom", "back"); if not, they are numbered.
     */
    private fun builtInLabel(context: Context, info: AudioDeviceInfo, count: Int, number: Int): String {
        val address = info.address.lowercase()
        val place = when {
            "bottom" in address -> R.string.place_bottom
            "back" in address || "rear" in address -> R.string.place_back
            "top" in address -> R.string.place_top
            "front" in address -> R.string.place_front
            else -> null
        }
        return when {
            place != null -> context.getString(R.string.input_builtin_at, context.getString(place))
            count > 1 -> context.getString(R.string.input_builtin_n, number)
            else -> context.getString(R.string.input_builtin)
        }
    }

    /** One line per microphone the phone reports, with where it is and where it points. */
    fun describeMicrophones(context: Context): List<String> = try {
        context.getSystemService(AudioManager::class.java).microphones.mapIndexed { index, mic ->
            val pos = mic.position
            val dir = mic.orientation
            val unknown = { c: MicrophoneInfo.Coordinate3F -> c.x == -1f && c.y == -1f && c.z == -1f }
            val parts = buildList {
                add(
                    when (mic.location) {
                        MicrophoneInfo.LOCATION_PERIPHERAL -> context.getString(R.string.mic_loc_external)
                        else -> context.getString(R.string.mic_loc_body)
                    },
                )
                if (!unknown(pos)) {
                    add(context.getString(if (pos.y >= 0f) R.string.mic_pos_top else R.string.mic_pos_bottom))
                }
                if (!unknown(dir)) {
                    when {
                        dir.z > 0.5f -> add(context.getString(R.string.mic_dir_front))
                        dir.z < -0.5f -> add(context.getString(R.string.mic_dir_back))
                        dir.y < -0.5f -> add(context.getString(R.string.mic_dir_down))
                        dir.y > 0.5f -> add(context.getString(R.string.mic_dir_up))
                    }
                }
            }
            "${index + 1}. ${parts.joinToString(", ")}"
        }
    } catch (e: Exception) {
        emptyList()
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
