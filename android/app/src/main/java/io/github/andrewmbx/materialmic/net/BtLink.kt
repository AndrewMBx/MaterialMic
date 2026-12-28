package io.github.andrewmbx.materialmic.net

import android.Manifest
import android.annotation.SuppressLint
import android.bluetooth.BluetoothClass
import android.bluetooth.BluetoothDevice
import android.bluetooth.BluetoothManager
import android.content.Context
import android.content.pm.PackageManager
import android.os.Build
import java.util.UUID

/** Bluetooth (RFCOMM), see docs/PROTOCOL.md: the computers bonded with this phone. */
object BtLink {
    val SERVICE: UUID = UUID.fromString("b17d2dd0-d981-4109-923a-c72238214b71")

    /** Android 12 and later ask the person ("Nearby devices"); before that the manifest is enough. */
    fun allowed(context: Context): Boolean =
        Build.VERSION.SDK_INT < Build.VERSION_CODES.S ||
            context.checkSelfPermission(Manifest.permission.BLUETOOTH_CONNECT) == PackageManager.PERMISSION_GRANTED

    /** Bonded computers, the one that worked last first. Empty if Bluetooth is off or not allowed. */
    @SuppressLint("MissingPermission")
    fun candidates(context: Context, last: String?): List<BluetoothDevice> = try {
        val adapter = context.applicationContext.getSystemService(BluetoothManager::class.java)?.adapter
        if (adapter == null || !allowed(context) || !adapter.isEnabled) {
            emptyList()
        } else {
            (adapter.bondedDevices ?: emptySet<BluetoothDevice>())
                .filter { it.address == last || it.bluetoothClass?.majorDeviceClass == BluetoothClass.Device.Major.COMPUTER }
                .sortedBy { if (it.address == last) 0 else 1 }
        }
    } catch (e: SecurityException) {
        emptyList()
    }
}
