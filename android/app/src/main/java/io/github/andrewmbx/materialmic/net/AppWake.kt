package io.github.andrewmbx.materialmic.net

import android.Manifest
import android.content.Context
import android.content.pm.PackageManager
import androidx.core.content.ContextCompat
import io.github.andrewmbx.materialmic.audio.MicCaptureService

/**
 * Lets a paired PC connect to the phone while the app's screen is open, even with "Ready for the
 * PC" turned off. It stops when the screen goes away (the background waiting is the "ready" switch).
 */
object AppWake {
    private var listener: WakeListener? = null

    @Synchronized
    fun start(context: Context) {
        if (listener != null) return
        val app = context.applicationContext
        val created = WakeListener(app, PairingStore(app)) { pc, address ->
            // Without the microphone permission (the first run) there is nothing to wake: the listener
            // is only there so a PC can find this phone and pair.
            if (ContextCompat.checkSelfPermission(app, Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED) {
                MicCaptureService.wake(app, pc.id, address.hostString, address.port)
            }
        }
        try {
            created.start()
            listener = created
        } catch (e: Exception) {
            created.stop()
        }
    }

    @Synchronized
    fun stop() {
        listener?.stop()
        listener = null
    }
}
