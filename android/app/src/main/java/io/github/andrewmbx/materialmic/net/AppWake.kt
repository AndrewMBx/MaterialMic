package io.github.andrewmbx.materialmic.net

import android.content.Context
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
            MicCaptureService.wake(app, pc.id, address.hostString, address.port)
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
