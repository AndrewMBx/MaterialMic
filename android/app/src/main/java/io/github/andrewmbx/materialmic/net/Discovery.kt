package io.github.andrewmbx.materialmic.net

import android.content.Context
import android.net.nsd.NsdManager
import android.net.nsd.NsdServiceInfo
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update

data class FoundPc(val id: String, val name: String, val host: String, val port: Int)

/** Finds receivers on the local network by their mDNS announcement (`_materialmic._tcp`). */
@Suppress("DEPRECATION")
class Discovery(context: Context) {
    private val manager = context.applicationContext.getSystemService(NsdManager::class.java)
    private val _found = MutableStateFlow<Map<String, FoundPc>>(emptyMap())
    val found: StateFlow<Map<String, FoundPc>> = _found.asStateFlow()

    private val pending = ArrayDeque<NsdServiceInfo>()
    private var resolving = false
    private var listener: NsdManager.DiscoveryListener? = null

    @Synchronized
    fun start() {
        if (listener != null) return
        val l = object : NsdManager.DiscoveryListener {
            override fun onDiscoveryStarted(serviceType: String) = Unit
            override fun onDiscoveryStopped(serviceType: String) = Unit
            override fun onStartDiscoveryFailed(serviceType: String, errorCode: Int) = Unit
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
        _found.value = emptyMap()
    }

    @Synchronized
    private fun resolveNext() {
        if (resolving) return
        val next = pending.removeFirstOrNull() ?: return
        resolving = true
        manager.resolveService(next, object : NsdManager.ResolveListener {
            override fun onResolveFailed(info: NsdServiceInfo, errorCode: Int) = done()

            override fun onServiceResolved(info: NsdServiceInfo) {
                val host = info.host?.hostAddress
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
