package io.github.andrewmbx.materialmic.net

import android.content.Context
import android.net.nsd.NsdManager
import android.net.nsd.NsdServiceInfo
import android.os.Handler
import android.os.Looper
import java.net.Inet4Address
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update

data class FoundPc(
    val id: String,
    val name: String,
    /** Its address, or (over Bluetooth) the computer's Bluetooth address. */
    val host: String,
    val port: Int,
    val via: LinkVia = LinkVia.WIFI,
)

/** Finds receivers on the local network by their mDNS announcement (`_materialmic._tcp`). */
@Suppress("DEPRECATION")
class Discovery(context: Context) {
    private val manager = context.applicationContext.getSystemService(NsdManager::class.java)
    private val _found = MutableStateFlow<Map<String, FoundPc>>(emptyMap())
    val found: StateFlow<Map<String, FoundPc>> = _found.asStateFlow()

    private val pending = ArrayDeque<NsdServiceInfo>()
    private var resolving = false
    private var listener: NsdManager.DiscoveryListener? = null
    private val handler = Handler(Looper.getMainLooper())
    private var startFailures = 0
    private var stopped = false
    private val tries = HashMap<String, Int>()

    @Synchronized
    fun start() {
        stopped = false
        if (listener != null) return
        val l = object : NsdManager.DiscoveryListener {
            override fun onDiscoveryStarted(serviceType: String) = Unit
            override fun onDiscoveryStopped(serviceType: String) = Unit
            override fun onStartDiscoveryFailed(serviceType: String, errorCode: Int) {
                // Android sometimes refuses right after a search ended: try again in a moment.
                synchronized(this@Discovery) { listener = null }
                if (++startFailures <= 4) handler.postDelayed({ start() }, 700L * startFailures)
            }
            override fun onStopDiscoveryFailed(serviceType: String, errorCode: Int) = Unit

            override fun onServiceFound(info: NsdServiceInfo) {
                synchronized(this@Discovery) { pending.addLast(info) }
                resolveNext()
            }

            override fun onServiceLost(info: NsdServiceInfo) {
                _found.update { map -> map.filterKeys { it != idOf(info) } }
            }
        }
        listener = l
        try {
            manager.discoverServices(SERVICE_TYPE, NsdManager.PROTOCOL_DNS_SD, l)
        } catch (e: IllegalArgumentException) {
            listener = null
        }
    }

    @Synchronized
    fun stop() {
        stopped = true
        handler.removeCallbacksAndMessages(null)
        listener?.let {
            try {
                manager.stopServiceDiscovery(it)
            } catch (e: IllegalArgumentException) {
                // Already stopped.
            }
        }
        listener = null
        pending.clear()
        resolving = false
        tries.clear()
        _found.value = emptyMap()
    }

    @Synchronized
    private fun resolveNext() {
        if (resolving) return
        val next = pending.removeFirstOrNull() ?: return
        resolving = true
        manager.resolveService(next, object : NsdManager.ResolveListener {
            override fun onResolveFailed(info: NsdServiceInfo, errorCode: Int) {
                // Resolving fails now and then for no reason: ask again a few times.
                val n = synchronized(this@Discovery) { (tries[info.serviceName] ?: 0) + 1 }
                synchronized(this@Discovery) { tries[info.serviceName] = n }
                if (n <= 3 && !stopped) {
                    handler.postDelayed({
                        synchronized(this@Discovery) { pending.addLast(info) }
                        resolveNext()
                    }, 400L)
                }
                done()
            }

            override fun onServiceResolved(info: NsdServiceInfo) {
                // Only an IPv4 address: a link-local IPv6 one cannot be used without its interface.
                val host = (info.host as? Inet4Address)?.hostAddress
                if (host != null) {
                    val id = idOf(info)
                    val name = info.attributes["name"]?.toString(Charsets.UTF_8) ?: id.take(6)
                    _found.update { it + (id to FoundPc(id, name, host, info.port)) }
                }
                done()
            }

            private fun done() {
                synchronized(this@Discovery) { resolving = false }
                resolveNext()
            }
        })
    }

    /** The receiver names its service with its own id, so the name is the id (maybe with " (2)"). */
    private fun idOf(info: NsdServiceInfo): String = info.serviceName.substringBefore(' ')

    companion object {
        const val SERVICE_TYPE = "_materialmic._tcp."
    }
}
