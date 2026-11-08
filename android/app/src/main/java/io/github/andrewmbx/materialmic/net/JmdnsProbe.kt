package io.github.andrewmbx.materialmic.net

import android.content.Context
import android.net.wifi.WifiManager
import java.net.InetSocketAddress
import javax.jmdns.JmDNS

/**
 * A second way to find a PC, for when Android's own search misses it: it asks the network itself
 * (mDNS) and waits for the answer. Runs on its own thread until [stop]; [found] is set when the PC
 * with the wanted id answers.
 */
class JmdnsProbe(private val context: Context, private val pcId: String) {
    @Volatile var found: InetSocketAddress? = null
        private set
    @Volatile private var stopped = false
    private var thread: Thread? = null

    fun start() {
        if (thread != null) return
        thread = Thread({ run() }, "MaterialMic-mdns").also { it.isDaemon = true; it.start() }
    }

    fun stop() {
        stopped = true
        thread?.interrupt()
    }

    private fun run() {
        val wifi = context.applicationContext.getSystemService(WifiManager::class.java)
        // Phones drop multicast packets unless an app asks for them.
        val lock = wifi?.createMulticastLock("MaterialMic:mdns")?.also { it.setReferenceCounted(false) }
        var jmdns: JmDNS? = null
        try {
            lock?.acquire()
            val local = Lan.localAddress(context)
            jmdns = if (local != null) JmDNS.create(local, "MaterialMic") else JmDNS.create()
            while (!stopped && found == null) {
                val list = jmdns.list(SERVICE_TYPE, 1_500)
                val match = list.firstOrNull { it.getPropertyString("id") == pcId || it.name.substringBefore(' ') == pcId }
                if (match != null) {
                    // Several addresses can come back (virtual adapters): take the one on our own network.
                    val prefix = local?.address?.take(3)
                    val addresses = match.inet4Addresses.toList()
                    val best = addresses.firstOrNull { a -> prefix != null && a.address.take(3) == prefix } ?: addresses.firstOrNull()
                    if (best != null) found = InetSocketAddress(best.hostAddress, match.port)
                }
            }
        } catch (e: Exception) {
            // No network or no permission: Android's own search is still running.
        } finally {
            try {
                jmdns?.close()
            } catch (e: Exception) {
                // Already closed.
            }
            try {
                if (lock?.isHeld == true) lock.release()
            } catch (e: Exception) {
                // Already released.
            }
        }
    }

    private companion object {
        const val SERVICE_TYPE = "_materialmic._tcp.local."
    }
}
